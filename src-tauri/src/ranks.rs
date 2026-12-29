// Rangos para las tarjetas, la pestaña Perfil y tu MMR sin ventana. Con token de Prime los
// saca de Prime; sin él, del servidor de rangos (server/), que tiene el suyo; y si ese no
// responde, de tracker.gg.
use rl_prime::{Api, Fail, Prime, TokenInfo, Who};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::process::Stdio;
use std::sync::Mutex;
use std::time::Duration;
use tauri::State;
use tokio::time::Instant;

const SERVER: &str = "https://roypara.com/api/rank";
const TRACKER: &str = "https://api.tracker.gg/api/v2/rocket-league/standard/profile";

// tracker.gg responde 429 "Warden::Challenge" (captcha) a las ráfagas, así que cada consulta
// pasa por: caché -> de una en una con separación -> espera global creciente tras un 429/403.
// Mientras espera, se sirve lo que hubiera guardado, aunque sea viejo.
const TTL: Duration = Duration::from_secs(15 * 60); // consultas normales
const FRESH_TTL: Duration = Duration::from_secs(45); // sondeo del MMR tras la partida
const NOT_FOUND_TTL: Duration = Duration::from_secs(10 * 60);
const SPACING: Duration = Duration::from_millis(1500);
const COOLDOWN_BASE: Duration = Duration::from_secs(60);
const COOLDOWN_MAX: Duration = Duration::from_secs(5 * 60);
const SERVER_REST: Duration = Duration::from_secs(60);

#[derive(Debug, Serialize, PartialEq)]
pub struct Found {
  data: Value,
  // De dónde sale: "prime", "server", y de tracker.gg "hit", "stale" o "miss".
  cache: &'static str,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Player {
  platform: Option<String>,
  identifier: Option<String>,
  primary_id: Option<String>,
  name: Option<String>,
}

#[derive(Default)]
struct Tracker {
  cache: HashMap<String, (Instant, Option<Value>)>, // None = no hay tal jugador
  cooldown_until: Option<Instant>,
  cooldown_step: u32,
}

pub struct Ranks {
  client: reqwest::Client,
  prime: Prime,
  server_down_until: Mutex<Option<Instant>>,
  tracker: Mutex<Tracker>,
  // La siguiente llamada a tracker.gg, y de quién es el turno.
  turn: tokio::sync::Mutex<Option<Instant>>,
}

impl Ranks {
  pub fn new() -> Self {
    let client = reqwest::Client::builder().user_agent(concat!("RL-Match-Pulse/", env!("CARGO_PKG_VERSION"))).build().expect("HTTP client");
    Self { client, prime: Prime::default(), server_down_until: Mutex::default(), tracker: Mutex::default(), turn: tokio::sync::Mutex::default() }
  }

  fn api(&self, token: String) -> Api {
    rl_prime::api(self.client.clone(), token)
  }

  async fn ask_server(&self, params: &[(&str, &str)]) -> Result<Value, Fail> {
    let res = self.client.get(SERVER).query(params).timeout(Duration::from_secs(35)).send().await?;
    let status = res.status().as_u16();
    server_reply(status, res.json().await.ok())
  }

  // None = el servidor no puede contestar ahora, y se prueba otra cosa.
  async fn from_server(&self, id: &str, name: &str, fresh: bool) -> Result<Option<Value>, Fail> {
    if self.server_down_until.lock().unwrap().is_some_and(|t| Instant::now() < t) {
      return Ok(None);
    }
    let mut params = vec![("id", id), ("name", name)];
    if fresh {
      params.push(("fresh", "1"));
    }
    match self.ask_server(&params).await {
      Ok(data) => Ok(Some(data)),
      Err(e) if only_this_player(&e) => Err(e),
      Err(e) => {
        eprintln!("[RANKS] server: {} {}", e.status, e.message);
        *self.server_down_until.lock().unwrap() = Some(Instant::now() + SERVER_REST);
        Ok(None)
      }
    }
  }

  async fn lookup(&self, token: String, player: Player, fresh: bool) -> Result<Found, Fail> {
    let identifier = player.identifier.unwrap_or_default();
    let name = player.name.filter(|n| !n.is_empty()).unwrap_or_else(|| identifier.clone());
    if let Some(id) = player.primary_id.filter(|id| !id.is_empty()) {
      if !token.is_empty() {
        return Ok(Found { data: self.prime.profile(&self.api(token), &id, &name).await?, cache: "prime" });
      }
      if let Some(data) = self.from_server(&id, &name, fresh).await? {
        return Ok(Found { data, cache: "server" });
      }
    }
    match player.platform.as_deref().and_then(tracker_platform) {
      Some(platform) if !identifier.is_empty() => {
        self.from_tracker(platform, &identifier, fresh, async |url| {
          tauri::async_runtime::spawn_blocking(move || curl(&url)).await.map_err(|e| Fail::new(0, e.to_string()))?
        }).await
      }
      _ => Err(Fail::new(400, "Invalid platform or identifier")),
    }
  }

  // Lo que ya se sabe sin llamar, o None si hay que llamar.
  fn known(&self, key: &str, fresh: bool) -> Option<Result<Found, Fail>> {
    let tracker = self.tracker.lock().unwrap();
    let hit = tracker.cache.get(key);
    if let Some((at, data)) = hit {
      let ttl = if data.is_none() { NOT_FOUND_TTL } else if fresh { FRESH_TTL } else { TTL };
      if at.elapsed() < ttl {
        return Some(data.clone().map(|data| Found { data, cache: "hit" }).ok_or_else(not_on_tracker));
      }
    }
    let wait = tracker.cooldown_until?.checked_duration_since(Instant::now()).filter(|w| !w.is_zero())?;
    Some(match hit {
      Some((_, Some(data))) => Ok(Found { data: data.clone(), cache: "stale" }),
      _ => Err(Fail { retry_after: Some(wait.as_secs_f64().ceil() as u64), ..Fail::new(429, "tracker.gg is rate-limiting this PC") }),
    })
  }

  async fn from_tracker(&self, platform: &str, identifier: &str, fresh: bool, get: impl AsyncFnOnce(String) -> Result<String, Fail>) -> Result<Found, Fail> {
    let key = format!("{platform}/{}", identifier.to_lowercase());
    if let Some(known) = self.known(&key, fresh) {
      return known;
    }
    let mut turn = self.turn.lock().await;
    // Mientras esperaba, otro puede haber preguntado por el mismo o haberse topado con el límite.
    if let Some(known) = self.known(&key, fresh) {
      return known;
    }
    if let Some(next) = *turn {
      tokio::time::sleep_until(next).await;
    }
    let result = get(tracker_url(platform, identifier)).await.and_then(|out| tracker_reply(&out));
    *turn = Some(Instant::now() + SPACING);
    drop(turn);
    match result {
      Ok(data) => {
        let mut tracker = self.tracker.lock().unwrap();
        tracker.cooldown_step = 0;
        tracker.cache.insert(key, (Instant::now(), Some(data.clone())));
        Ok(Found { data, cache: "miss" })
      }
      Err(e) if e.status == 404 => {
        self.tracker.lock().unwrap().cache.insert(key, (Instant::now(), None));
        Err(e)
      }
      Err(e) if matches!(e.status, 403 | 429) => {
        {
          let mut tracker = self.tracker.lock().unwrap();
          let wait = COOLDOWN_BASE.saturating_mul(2u32.saturating_pow(tracker.cooldown_step)).min(COOLDOWN_MAX);
          tracker.cooldown_step += 1;
          tracker.cooldown_until = Some(Instant::now() + wait);
          eprintln!("[TRACKER] rate-limited ({}), cooling down {} s", e.status, wait.as_secs());
        }
        self.known(&key, fresh).unwrap_or(Err(e))
      }
      Err(e) => Err(e),
    }
  }

  // Tus rangos, para apuntar el MMR sin ventana. Sin la espera ni las alternativas de arriba.
  pub async fn mine(&self, source: MmrSource) -> Result<Vec<Value>, Fail> {
    match source {
      MmrSource::Prime { token, player_id } => self.prime.ranks(&self.api(token), &player_id).await,
      MmrSource::Server { primary_id, name } => {
        let mut data = self.ask_server(&[("id", &primary_id), ("name", &name), ("fresh", "1")]).await?;
        let Value::Array(mut list) = data["segments"].take() else { return Err(Fail::new(0, "no segments")) };
        list.retain(|s| s["type"] == "playlist");
        Ok(list)
      }
    }
  }
}

// De dónde sale tu MMR, para mirarlo tras cada partida cuando no hay ventana.
#[derive(Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum MmrSource {
  Prime { token: String, player_id: String },
  Server { primary_id: String, name: String },
}

fn server_reply(status: u16, body: Option<Value>) -> Result<Value, Fail> {
  match (status, body) {
    (200..300, Some(body)) => Ok(body),
    (400, Some(_)) => Err(Fail::new(404, "player not found")),
    (status, Some(body)) => Err(Fail::new(status, body["error"].as_str().unwrap_or("unavailable"))),
    (_, None) => Err(Fail::new(0, format!("HTTP {status}"))), // una página de error, no el servidor
  }
}

// El Worker también da 404 si la ruta no existe: solo este es "no hay tal jugador". Y un 502
// es un fallo suelto de Prime: se reintenta este jugador, no el resto.
fn only_this_player(e: &Fail) -> bool {
  e.status == 502 || (e.status == 404 && e.message == "player not found")
}

fn not_on_tracker() -> Fail {
  Fail::new(404, "Player not found on tracker.gg")
}

// Prefijo de plataforma nuestro -> el de tracker.gg
fn tracker_platform(raw: &str) -> Option<&'static str> {
  Some(match raw.to_ascii_lowercase().as_str() {
    "epic" => "epic",
    "steam" => "steam",
    "psn" | "playstation" | "ps4" | "ps5" => "psn",
    "xbox" | "xboxone" | "xbl" => "xbl",
    "switch" | "nintendo" => "switch",
    _ => return None,
  })
}

fn tracker_url(platform: &str, identifier: &str) -> String {
  let mut url = format!("{TRACKER}/{platform}/");
  for b in identifier.bytes() {
    match b {
      b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => url.push(b as char),
      _ => url += &format!("%{b:02X}"),
    }
  }
  url
}

const STATUS_MARK: &str = "\n__HTTP_STATUS__:";

fn tracker_reply(out: &str) -> Result<Value, Fail> {
  let (body, status) = out.rsplit_once(STATUS_MARK).unwrap_or((out, ""));
  let status: u16 = status.trim().parse().unwrap_or(0);
  match status {
    200..300 => {}
    404 => return Err(not_on_tracker()),
    _ => return Err(Fail::new(status, format!("Upstream HTTP {status}"))),
  }
  let mut json: Value = serde_json::from_str(body).map_err(|_| Fail::new(502, "Non-JSON response from tracker.gg"))?;
  if let Some(first) = json["errors"].get(0) {
    return Err(Fail::new(502, first["message"].as_str().unwrap_or("tracker.gg error")));
  }
  Ok(if json["data"].is_null() { json } else { json["data"].take() })
}

// El cuerpo y, detrás, STATUS_MARK con el HTTP. curl del sistema a propósito: Cloudflare
// bloquea otros clientes por su huella TLS.
fn curl(url: &str) -> Result<String, Fail> {
  const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36";
  let mut cmd = std::process::Command::new("curl");
  cmd.args(["-s", "-S", "--compressed", "--max-time", "30", "-w", &format!("{STATUS_MARK}%{{http_code}}"), "-A", UA]);
  for header in ["Accept: application/json, text/plain, */*", "Accept-Language: en-US,en;q=0.9", "Origin: https://rocketleague.tracker.network", "Referer: https://rocketleague.tracker.network/"] {
    cmd.args(["-H", header]);
  }
  cmd.arg(url).stdin(Stdio::null());
  #[cfg(windows)]
  std::os::windows::process::CommandExt::creation_flags(&mut cmd, 0x0800_0000); // sin ventana de consola
  let out = cmd.output().map_err(|e| Fail::new(0, format!("curl failed to start: {e}")))?;
  if !out.status.success() {
    return Err(Fail::new(0, format!("curl exited {}: {}", out.status, String::from_utf8_lossy(&out.stderr).trim())));
  }
  Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

// --- Para la ventana (src/ranks.js). El token lo guarda ella; vacío = no hay. ---
#[tauri::command]
pub async fn rank_lookup(ranks: State<'_, Ranks>, token: String, player: Player, fresh: bool) -> Result<Found, Fail> {
  ranks.lookup(token, player, fresh).await
}

// Todo lo de la pestaña Perfil. El jugador llega con su ID, o con plataforma y nombre.
#[tauri::command]
pub async fn rank_profile(ranks: State<'_, Ranks>, token: String, player: Player, fresh: bool) -> Result<Value, Fail> {
  let name = player.name.unwrap_or_default();
  let platform = player.platform.unwrap_or_default();
  let id = player.primary_id.filter(|id| !id.is_empty());
  if !token.is_empty() {
    let who = match id {
      Some(primary_id) => Who::Id { primary_id, name },
      None => Who::Name { platform, name },
    };
    return ranks.prime.full_profile(&ranks.api(token), &who).await;
  }
  let who = id.as_deref().map_or(("platform", platform.as_str()), |id| ("id", id));
  let mut params = vec![("full", "1"), ("name", &name), who];
  if fresh {
    params.push(("fresh", "1"));
  }
  ranks.ask_server(&params).await
}

#[tauri::command]
pub async fn rank_token_check(ranks: State<'_, Ranks>, token: String) -> Result<TokenInfo, Fail> {
  rl_prime::check_token(&ranks.api(token)).await
}

// La cuenta de Epic de un jugador de otra plataforma.
#[tauri::command]
pub async fn rank_player_id(ranks: State<'_, Ranks>, token: String, primary_id: String, name: String) -> Result<String, Fail> {
  ranks.prime.player_id(&ranks.api(token), &primary_id, &name).await
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde_json::json;

  fn page(status: u16, body: &str) -> Result<String, Fail> {
    Ok(format!("{body}{STATUS_MARK}{status}"))
  }

  #[test]
  fn one_player_failing_never_sends_everyone_to_tracker() {
    let fail = |status, error: &str| server_reply(status, Some(json!({ "error": error }))).unwrap_err();
    for (e, seen) in [(fail(404, "player not found"), 404), (fail(400, "invalid player"), 404), (fail(502, "unavailable"), 502)] {
      assert!(only_this_player(&e));
      assert_eq!(e.status, seen);
    }
    for e in [fail(503, "unavailable"), fail(429, "too many requests"), fail(404, "not found"), server_reply(404, None).unwrap_err()] {
      assert!(!only_this_player(&e), "{e:?}");
    }
    assert_eq!(server_reply(200, Some(json!({ "segments": [] }))), Ok(json!({ "segments": [] })));
  }

  #[test]
  fn tracker_addresses_and_replies() {
    assert_eq!(tracker_url("psn", "Yo Mismo/ñ"), format!("{TRACKER}/psn/Yo%20Mismo%2F%C3%B1"));
    assert_eq!(tracker_platform("PS5"), Some("psn"));
    assert_eq!(tracker_platform("unknown"), None);
    let read = |status, body| tracker_reply(&page(status, body).unwrap());
    assert_eq!(read(200, r#"{"data":{"segments":[]}}"#), Ok(json!({ "segments": [] })));
    assert_eq!(read(200, "<html>").unwrap_err().status, 502);
    assert_eq!(read(200, r#"{"errors":[{"message":"x"}]}"#).unwrap_err().message, "x");
    assert_eq!(read(404, "").unwrap_err().status, 404);
    assert_eq!(read(429, "").unwrap_err().status, 429);
  }

  #[test]
  fn the_window_reads_errors_and_sources_by_name() {
    let e = Fail { retry_after: Some(9), ..Fail::new(429, "x") };
    assert_eq!(serde_json::to_value(e).unwrap(), json!({ "status": 429, "message": "x", "retryAfter": 9 }));
    let source = json!({ "kind": "server", "primaryId": "Steam|7|0", "name": "Yo" });
    assert!(matches!(serde_json::from_value(source).unwrap(), MmrSource::Server { primary_id, .. } if primary_id == "Steam|7|0"));
    let source = json!({ "kind": "prime", "token": "t", "playerId": "Epic|a|0" });
    assert!(matches!(serde_json::from_value(source).unwrap(), MmrSource::Prime { player_id, .. } if player_id == "Epic|a|0"));
  }

  #[tokio::test(start_paused = true)]
  async fn tracker_is_asked_once_and_spaced_out() {
    let ranks = Ranks::new();
    let start = Instant::now();
    let ask = |id: &'static str, fresh| ranks.from_tracker("epic", id, fresh, async |_| page(200, r#"{"data":1}"#));
    let (a, b, c) = tokio::join!(ask("Uno", false), ask("uno", false), ask("dos", false));
    assert_eq!([a, b, c].map(|r| r.unwrap().cache), ["miss", "hit", "miss"]);
    assert_eq!(start.elapsed().as_secs_f64().round(), 2.0); // 1,5 s entre las dos
    tokio::time::advance(FRESH_TTL).await;
    assert_eq!(ask("uno", false).await.unwrap().cache, "hit");
    assert_eq!(ask("uno", true).await.unwrap().cache, "miss");
  }

  #[tokio::test(start_paused = true)]
  async fn a_limited_tracker_rests_and_serves_what_it_had() {
    let ranks = Ranks::new();
    let ask = async |id: &str, status| ranks.from_tracker("epic", id, false, async move |_| page(status, "1")).await;
    ask("uno", 200).await.unwrap();
    tokio::time::advance(TTL).await;
    assert_eq!(ask("uno", 429).await.unwrap().cache, "stale");
    assert_eq!(ask("dos", 200).await.unwrap_err().retry_after, Some(60)); // ni se pregunta
    tokio::time::advance(COOLDOWN_BASE).await;
    assert_eq!(ask("dos", 403).await.unwrap_err().retry_after, Some(120));
    tokio::time::advance(2 * COOLDOWN_BASE).await;
    assert_eq!(ask("dos", 200).await.unwrap().cache, "miss");
    assert_eq!(ask("tres", 404).await.unwrap_err().status, 404);
    assert_eq!(ask("tres", 200).await.unwrap_err().status, 404); // se recuerda
  }
}
