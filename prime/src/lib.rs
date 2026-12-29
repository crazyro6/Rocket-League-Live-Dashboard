// Rangos desde Prime (https://prime.rocketplanet.gg/docs). Lo usan la app (con el token de
// quien tenga uno) y el servidor de rangos (server/). Devuelve la misma forma de perfil que
// tracker.gg, para que quien lo pinta no distinga la fuente.
use futures_util::future::{BoxFuture, FutureExt, join, join_all};
use indexmap::IndexMap;
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::time::Instant;

const BASE: &str = "https://prime.rocketplanet.gg";
const TIMEOUT: Duration = Duration::from_secs(30); // la primera petición arranca el cliente de RL en Prime y tarda más
const ROMAN: [&str; 4] = ["I", "II", "III", "IV"];
const TIERS: [&str; 7] = ["Bronze", "Silver", "Gold", "Platinum", "Diamond", "Champion", "Grand Champion"];

// El mismo error para todos: `status` es el HTTP que le corresponde, o 0 si no hubo respuesta.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Fail {
  pub status: u16,
  pub message: String,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub retry_after: Option<u64>,
}

impl Fail {
  pub fn new(status: u16, message: impl Into<String>) -> Self {
    Self { status, message: message.into(), retry_after: None }
  }
}

// Solo el motivo: el error completo lleva la dirección, con el jugador que se buscaba.
impl From<reqwest::Error> for Fail {
  fn from(e: reqwest::Error) -> Self {
    Self::new(0, if e.is_timeout() { "timed out" } else { "no connection" })
  }
}

// Olvida lo más viejo: en el servidor esto vive meses y no puede crecer sin fin.
pub struct Memory<V> {
  map: IndexMap<String, V>,
  max: usize,
}

impl<V> Memory<V> {
  pub fn new(max: usize) -> Self {
    Self { map: IndexMap::new(), max }
  }
  pub fn get(&self, key: &str) -> Option<&V> {
    self.map.get(key)
  }
  pub fn insert(&mut self, key: String, value: V) {
    self.map.shift_remove(&key);
    self.map.insert(key, value);
    if self.map.len() > self.max {
      self.map.shift_remove_index(0);
    }
  }
}

// Una petición a Prime: servicio, cuerpo y tope de tiempo -> HTTP y JSON, si lo era. Aparte,
// para que el servidor las cuente y los tests no salgan a internet.
pub type Reply = BoxFuture<'static, Result<(u16, Option<Value>), Fail>>;
pub type Api = Arc<dyn Fn(&'static str, Value, Duration) -> Reply + Send + Sync>;

pub fn api(client: reqwest::Client, token: String) -> Api {
  Arc::new(move |service, body, timeout| {
    let method = reqwest::Method::from_bytes(b"QUERY").expect("valid method");
    let req = client.request(method, format!("{BASE}/{service}")).bearer_auth(&token).json(&body).timeout(timeout);
    async move {
      let res = req.send().await?;
      Ok((res.status().as_u16(), res.json().await.ok()))
    }
    .boxed()
  })
}

async fn query(api: &Api, service: &'static str, body: Value, timeout: Duration) -> Result<Value, Fail> {
  let (http, mut json) = api(service, body, timeout).await?;
  let kind = json.as_ref().and_then(|j| j["Error"]["Type"].as_str()).filter(|t| !t.is_empty()).map(String::from);
  if kind.as_deref() == Some("InvalidPlayer") {
    return Err(not_found());
  }
  let reason = kind.clone().unwrap_or_else(|| format!("HTTP {http}"));
  // 401/403/409 = token, caducidad o cuenta: la app lo enseña como aviso.
  if matches!(http, 401 | 403 | 409) {
    return Err(Fail::new(http, reason));
  }
  // Un error también puede venir con HTTP 200.
  match json.as_mut().map(|j| j["Result"].take()) {
    Some(result) if (200..300).contains(&http) && kind.is_none() && !result.is_null() => Ok(result),
    _ => Err(Fail::new(502, format!("Prime {service}: {reason}"))),
  }
}

fn not_found() -> Fail {
  Fail::new(404, "Player not found on Prime")
}

// Prefijo del PrimaryId del juego -> plataforma de Prime
fn platform_of(raw: &str) -> Option<&'static str> {
  Some(match raw.to_ascii_lowercase().as_str() {
    "epic" => "Epic",
    "steam" => "Steam",
    "ps4" | "ps5" | "psn" | "playstation" => "PS4",
    "xboxone" | "xbox" | "xbl" => "XboxOne",
    "switch" | "nintendo" => "Switch",
    _ => return None,
  })
}

fn items(v: &Value) -> &[Value] {
  v.as_array().map_or(&[], Vec::as_slice)
}

// Los números grandes llegan como texto.
fn number(v: &Value) -> Option<f64> {
  v.as_f64().or_else(|| v.as_str()?.trim().parse().ok())
}

fn whole(n: f64) -> Value {
  if n.fract() == 0.0 && n.abs() < 9e15 { json!(n as i64) } else { json!(n) }
}

fn tier_name(tier: i64) -> String {
  match tier {
    0 => "Unranked".into(),
    22 => "Supersonic Legend".into(),
    1..=21 => format!("{} {}", TIERS[(tier as usize - 1) / 3], ROMAN[(tier as usize - 1) % 3]),
    _ => format!("Tier {tier}"),
  }
}

fn roman(division: i64) -> Option<&'static str> {
  ROMAN.get(usize::try_from(division).ok()?).copied()
}

// PsyNet usa la escala interna (~50); el juego y tracker.gg muestran x20 + 100.
fn to_mmr(v: &Value) -> i64 {
  (v.as_f64().unwrap_or(0.0) * 20.0 + 100.0 + 0.5).floor() as i64
}

fn segments(skills: &Value) -> Vec<Value> {
  let segment = |s: &Value| {
    let (tier, division) = (s["Tier"].as_i64().unwrap_or(0), s["Division"].as_i64().unwrap_or(0));
    let mut stats = json!({
      "tier": { "value": tier, "metadata": { "name": tier_name(tier) } },
      "rating": { "value": to_mmr(&s["MMR"]) },
    });
    if (1..22).contains(&tier) {
      let name = roman(division).map_or_else(|| division.to_string(), String::from);
      stats["division"] = json!({ "value": division, "metadata": { "name": format!("Division {name}") } });
    }
    json!({ "type": "playlist", "attributes": { "playlistId": s["Playlist"] }, "stats": stats })
  };
  items(skills).iter().map(segment).collect()
}

fn thousands(n: f64) -> String {
  let digits = (n as i64).to_string();
  let mut out = String::new();
  for (i, c) in digits.chars().enumerate() {
    if i > 0 && (digits.len() - i) % 3 == 0 {
      out.push(',');
    }
    out.push(c);
  }
  out
}

// Con un decimal. Los empates exactos (12,25) van hacia arriba; Rust los lleva al par.
fn one_decimal(n: f64) -> String {
  let tie = (n * 4.0) % 2.0 == 1.0;
  format!("{:.1}", if tie { n.next_up() } else { n })
}

fn career_segment(wins: Option<f64>, goals: Option<f64>, shots: Option<f64>) -> Value {
  let show = |text: Option<String>| text.map_or_else(|| json!({}), |t| json!({ "displayValue": t }));
  let ratio = goals.zip(shots.filter(|s| *s != 0.0)).map(|(g, s)| one_decimal(g / s * 100.0));
  json!({
    "type": "overview",
    "stats": { "wins": show(wins.map(thousands)), "goals": show(goals.map(thousands)), "goalShotRatio": show(ratio) },
  })
}

// Los totales de carrera se guardan un rato para no repetirlos en cada sondeo de MMR.
const CAREER_TTL: Duration = Duration::from_secs(10 * 60);

pub struct Prime {
  ids: Mutex<Memory<String>>,
  careers: Mutex<Memory<(Instant, Value)>>,
}

impl Default for Prime {
  fn default() -> Self {
    Self { ids: Mutex::new(Memory::new(5000)), careers: Mutex::new(Memory::new(5000)) }
  }
}

impl Prime {
  // Los rangos viven en la cuenta de Epic. Para otras plataformas se busca por nombre y solo
  // se acepta la cuenta cuyo ID enlazado coincide, para no enseñar el rango de otra persona
  // que se llame igual. La búsqueda da 100 resultados como mucho: si no aparece, se prueba el
  // ID de la plataforma (en PS4 suele responder).
  pub async fn player_id(&self, api: &Api, primary_id: &str, name: &str) -> Result<String, Fail> {
    let mut parts = primary_id.split('|');
    let platform = parts.next().and_then(platform_of);
    let (Some(platform), Some(id)) = (platform, parts.next().filter(|id| !id.is_empty())) else {
      return Err(Fail::new(400, "Invalid PrimaryId"));
    };
    if platform == "Epic" {
      return Ok(format!("Epic|{id}|0"));
    }
    if let Some(known) = self.ids.lock().unwrap().get(primary_id) {
      return Ok(known.clone());
    }
    match search(api, platform, name, |a| a["AccountID"] == id).await? {
      Some(found) => {
        self.ids.lock().unwrap().insert(primary_id.into(), found.clone());
        Ok(found)
      }
      None if platform == "Switch" => Err(not_found()), // no acepta sus ID
      None => Ok(format!("{platform}|{id}|0")),
    }
  }

  // Victorias, goles y % de tiros. Las rutas que los dan juntos (GetStatLeaderboardValuesFor*)
  // devuelven HTTP 500, así que se piden uno a uno. Son un extra: si fallan, el rango sale igual.
  async fn career(&self, api: &Api, player_id: &str) -> Option<Value> {
    let hit = self.careers.lock().unwrap().get(player_id).cloned();
    if let Some((at, segment)) = &hit && at.elapsed() < CAREER_TTL {
      return Some(segment.clone());
    }
    let one = async |stat: &str| {
      let body = json!({ "PlayerID": player_id, "Stat": stat });
      let r = query(api, "Stats/GetStatLeaderboardValueForUser", body, Duration::from_secs(5)).await?;
      Ok::<_, Fail>(if r["bHasValue"] == true { number(&r["Value"]) } else { None })
    };
    let all: Result<Vec<_>, Fail> = join_all(["Wins", "Goals", "Shots"].map(one)).await.into_iter().collect();
    match all {
      Ok(v) => {
        let segment = career_segment(v[0], v[1], v[2]);
        self.careers.lock().unwrap().insert(player_id.into(), (Instant::now(), segment.clone()));
        Some(segment)
      }
      Err(e) => {
        eprintln!("[PRIME] career stats: {}", e.message);
        hit.map(|(_, segment)| segment)
      }
    }
  }

  // El rango en cada modo, sin nada más.
  pub async fn ranks(&self, api: &Api, player_id: &str) -> Result<Vec<Value>, Fail> {
    let result = query(api, "Skills/GetPlayerSkill", json!({ "PlayerID": player_id }), TIMEOUT).await?;
    let list = segments(&result["Skills"]);
    // Vacío con un ID de plataforma = Prime no lo conoce, no "sin rango".
    if list.is_empty() && !player_id.starts_with("Epic|") { Err(not_found()) } else { Ok(list) }
  }

  // Lo de las tarjetas: rangos y totales de carrera.
  pub async fn profile(&self, api: &Api, primary_id: &str, name: &str) -> Result<Value, Fail> {
    let id = self.player_id(api, primary_id, name).await?;
    // Se espera a los dos aunque falle el rango: los totales ya están pedidos, y así se guardan.
    let (list, career) = join(self.ranks(api, &id), self.career(api, &id)).await;
    let mut list = list?;
    list.extend(career);
    Ok(json!({ "segments": list }))
  }

  // Todo lo que se enseña en la pestaña Perfil, en una sola petición. El nivel y la XP no
  // están: Prime solo los da de la cuenta del token.
  pub async fn full_profile(&self, api: &Api, who: &Who) -> Result<Value, Fail> {
    let (id, name) = match who {
      Who::Id { primary_id, name } => (self.player_id(api, primary_id, name).await?, name),
      Who::Name { platform, name } => (find_player(api, platform, name).await?, name),
    };
    let r = query(api, "Players/GetFullProfile", json!({ "PlayerID": id }), TIMEOUT).await?;
    let stats: BTreeMap<&str, Value> = items(&r["Leaderboards"])
      .iter()
      .filter(|l| l["bHasValue"] == true)
      .filter_map(|l| Some((l["LeaderboardID"].as_str()?, whole(number(&l["Value"])?))))
      .collect();
    let mode = |s: &Value| {
      let tier = s["Tier"].as_i64().unwrap_or(0);
      let division = s["Division"].as_i64().filter(|_| (1..22).contains(&tier)).and_then(roman);
      json!({
        "playlist": s["Playlist"], "tier": tier, "rank": tier_name(tier), "division": division,
        "mmr": to_mmr(&s["MMR"]), "matches": s["MatchesPlayed"],
        "streak": s["WinStreak"], // negativa: derrotas seguidas
      })
    };
    let text = |v: &Value| v.as_str().filter(|s| !s.is_empty()).map(String::from);
    let (club, reward) = (&r["ClubDetails"], &r["RewardLevels"]);
    Ok(json!({
      "playerId": id,
      "name": text(&r["PlayerData"]["PlayerName"]).as_ref().unwrap_or(name),
      "club": text(&club["ClubName"]).map(|n| json!({ "name": n, "tag": club["ClubTag"] })), // sin sus miembros
      "stats": stats,
      "reward": { "level": reward["SeasonLevel"].as_i64().unwrap_or(0), "wins": reward["SeasonLevelWins"].as_i64().unwrap_or(0) },
      "modes": items(&r["Skills"]).iter().map(mode).collect::<Vec<_>>(),
    }))
  }
}

pub enum Who {
  Id { primary_id: String, name: String },
  Name { platform: String, name: String },
}

// La cuenta de Epic de quien tenga enlazada una de esa plataforma que cumpla `same`.
async fn search(api: &Api, platform: &str, name: &str, same: impl Fn(&Value) -> bool) -> Result<Option<String>, Fail> {
  let r = query(api, "Resolver/SearchUsers", json!({ "Platform": platform, "SearchTerm": name }), TIMEOUT).await?;
  let linked = |u: &&Value| items(&u["LinkedAccounts"]).iter().any(|a| a["IdentityProvider"] == platform && same(a));
  Ok(items(&r["Users"]).iter().find(linked).and_then(|u| u["AccountID"].as_str()).map(|id| format!("Epic|{id}|0")))
}

// De un nombre a su cuenta de Epic, que es donde están los datos. Tiene que coincidir entero.
async fn find_player(api: &Api, platform: &str, name: &str) -> Result<String, Fail> {
  if platform == "Epic" {
    let r = query(api, "Resolver/ResolveUser", json!({ "User": name }), TIMEOUT).await?;
    return r["AccountID"].as_str().map(|id| format!("Epic|{id}|0")).ok_or_else(not_found);
  }
  let wanted = name.to_lowercase();
  search(api, platform, name, |a| a["DisplayName"].as_str().is_some_and(|n| n.to_lowercase() == wanted)).await?.ok_or_else(not_found)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenInfo {
  pub expires_at: Option<String>,
  // La cuenta del cliente de Rocket League de Prime, si ya estaba en marcha.
  pub account: Option<String>,
}

// Comprueba un token sin arrancar el cliente de Rocket League de Prime (arrancarlo echa del
// juego a la cuenta del token).
pub async fn check_token(api: &Api) -> Result<TokenInfo, Fail> {
  const WAIT: Duration = Duration::from_secs(10);
  let info = query(api, "Authorizations/GetAuthorizationInfo", json!({}), WAIT).await?;
  let client = query(api, "Client/GetClient", json!({}), WAIT).await?;
  let text = |v: &Value| v.as_str().map(String::from);
  Ok(TokenInfo { expires_at: text(&info["ExpiresAt"]), account: text(&client["Client"]["PlayerID"]) })
}

#[cfg(test)]
mod tests;
