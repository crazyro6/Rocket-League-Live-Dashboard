// A quién se contesta, con qué límites y qué se guarda. Sin red propia: main.rs pone el puerto.
use axum::http::{HeaderMap, Method, StatusCode, Uri, header::RETRY_AFTER};
use axum::response::{IntoResponse, Response};
use axum::{Json, Router};
use futures_util::FutureExt;
use futures_util::future::{BoxFuture, Shared};
use rl_prime::{Api, Fail, Memory, Prime, TokenInfo, Who};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::net::Ipv6Addr;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::time::Instant;

const MIN: Duration = Duration::from_secs(60);
const TTL: Duration = Duration::from_secs(15 * 60); // también para los no encontrados
const FRESH_TTL: Duration = Duration::from_secs(30); // tu propio MMR tras la partida
const IP_PER_MIN: u32 = 60; // una partida son ~8 consultas
const PRIME_PER_MIN: u32 = 120; // peticiones reales; cada jugador nuevo son hasta 5
const REFUSED_PAUSE: Duration = Duration::from_secs(5 * 60); // Prime rechaza el token: no insistir con cada jugador
const OUTAGE: u32 = 5; // fallos seguidos: es Prime, no un jugador
const PLATFORMS: [&str; 4] = ["Epic", "Steam", "PS4", "XboxOne"]; // en Switch, Prime casi nunca da el nombre

type Answer = Result<Arc<Value>, Fail>;

struct Hit {
  at: Instant,
  data: Option<Arc<Value>>, // None = no hay tal jugador
}

struct State {
  cache: Memory<Hit>,
  inflight: HashMap<String, Shared<BoxFuture<'static, Answer>>>,
  minute: Instant,
  prime_calls: u32,
  ips: HashMap<String, u32>,
  refused_until: Option<Instant>,
  failures: u32,
  ok: bool,
  expires_at: Option<String>,
  last_error: Option<String>,
}

impl State {
  fn this_minute(&mut self) -> &mut Self {
    if self.minute.elapsed() >= MIN {
      self.minute = Instant::now();
      self.prime_calls = 0;
      self.ips.clear();
    }
    self
  }
}

#[derive(Clone)]
pub struct Ranks {
  prime: Arc<Prime>,
  api: Api,
  state: Arc<Mutex<State>>,
}

impl Ranks {
  pub fn new(api: Api) -> Self {
    let state = Arc::new(Mutex::new(State {
      cache: Memory::new(5000),
      inflight: HashMap::new(),
      minute: Instant::now(),
      prime_calls: 0,
      ips: HashMap::new(),
      refused_until: None,
      failures: 0,
      ok: true,
      expires_at: None,
      last_error: None,
    }));
    let counter = state.clone();
    let counted: Api = Arc::new(move |service, body, timeout| {
      counter.lock().unwrap().this_minute().prime_calls += 1;
      api(service, body, timeout)
    });
    Self { prime: Arc::default(), api: counted, state }
  }

  pub fn router(&self) -> Router {
    let ranks = self.clone();
    Router::new().fallback(move |method: Method, uri: Uri, headers: HeaderMap| async move { ranks.answer(method, uri, headers).await })
  }

  // No arranca el cliente de Rocket League de Prime ni echa a nadie de la partida.
  pub async fn check_token(&self) -> Result<TokenInfo, Fail> {
    let info = rl_prime::check_token(&self.api).await?;
    self.state.lock().unwrap().expires_at = info.expires_at.clone();
    Ok(info)
  }

  // Solo el motivo: ni el token ni a quién se buscaba.
  pub fn failed(&self, e: &Fail) {
    eprintln!("[PRIME] {}", e.message);
    let mut state = self.state.lock().unwrap();
    state.ok = false;
    state.last_error = Some(e.message.clone());
    if matches!(e.status, 401 | 403 | 409) {
      state.refused_until = Some(Instant::now() + REFUSED_PAUSE);
    }
  }

  async fn answer(&self, method: Method, uri: Uri, headers: HeaderMap) -> Response {
    let ip = headers.get("x-client-ip").and_then(|v| v.to_str().ok()).unwrap_or("");
    let result = match (method, uri.path()) {
      (Method::GET, "/health") => {
        let s = self.state.lock().unwrap();
        let code = if s.ok { StatusCode::OK } else { StatusCode::SERVICE_UNAVAILABLE };
        return (code, Json(json!({ "ok": s.ok, "expiresAt": s.expires_at, "lastError": s.last_error }))).into_response();
      }
      (Method::GET, "/rank") => self.rank(uri.query().unwrap_or(""), &client_key(ip)).await,
      (Method::GET, _) => Err(Fail::new(404, "not found")),
      _ => Err(Fail::new(405, "method")),
    };
    match result {
      Ok(data) => Json(&*data).into_response(),
      Err(e) => {
        let code = StatusCode::from_u16(e.status).unwrap_or(StatusCode::SERVICE_UNAVAILABLE);
        let mut res = (code, Json(json!({ "error": e.message }))).into_response();
        if code == StatusCode::TOO_MANY_REQUESTS {
          res.headers_mut().insert(RETRY_AFTER, 60.into());
        }
        res
      }
    }
  }

  async fn rank(&self, query: &str, ip: &str) -> Answer {
    let Ask { key, who, full, fresh } = Ask::parse(query).ok_or_else(|| Fail::new(400, "invalid player"))?;
    let job = {
      let mut state = self.state.lock().unwrap();
      let count = state.this_minute().ips.entry(ip.into()).or_default();
      *count += 1;
      if *count > IP_PER_MIN {
        return Err(too_many());
      }
      if let Some(hit) = state.cache.get(&key)
        && hit.at.elapsed() < if fresh && hit.data.is_some() { FRESH_TTL } else { TTL }
      {
        return hit.data.clone().ok_or_else(not_found);
      }
      if let Some(job) = state.inflight.get(&key) {
        job.clone()
      } else {
        if state.refused_until.is_some_and(|t| Instant::now() < t) {
          return Err(unavailable(503));
        }
        if state.prime_calls >= PRIME_PER_MIN {
          return Err(too_many());
        }
        // En su propia tarea: si quien preguntaba se va, el resultado se guarda igual.
        let (ranks, id) = (self.clone(), key.clone());
        let task = tokio::spawn(async move {
          let answer = ranks.lookup(&id, &who, full).await;
          ranks.state.lock().unwrap().inflight.remove(&id);
          answer
        });
        let job = task.map(|r| r.unwrap_or_else(|_| Err(unavailable(503)))).boxed().shared();
        state.inflight.insert(key, job.clone());
        job
      }
    };
    job.await
  }

  async fn lookup(&self, key: &str, who: &Who, full: bool) -> Answer {
    let result = match who {
      Who::Id { primary_id, name } if !full => self.prime.profile(&self.api, primary_id, name).await,
      _ => self.prime.full_profile(&self.api, who).await,
    };
    let remember = |state: &mut State, data| state.cache.insert(key.into(), Hit { at: Instant::now(), data });
    match result {
      Ok(data) => {
        let data = Arc::new(data);
        let mut state = self.state.lock().unwrap();
        remember(&mut state, Some(data.clone()));
        (state.ok, state.last_error, state.failures) = (true, None, 0);
        Ok(data)
      }
      Err(e) if e.status == 400 => Err(e),
      Err(e) if e.status == 404 => {
        remember(&mut self.state.lock().unwrap(), None);
        Err(not_found())
      }
      Err(e) => {
        self.failed(&e);
        let mut state = self.state.lock().unwrap();
        if e.status == 502 {
          state.failures += 1;
        }
        // 502 = solo este jugador, la app reintenta luego; 503 = no hay servicio, busca en otro sitio.
        Err(unavailable(if e.status == 502 && state.failures < OUTAGE { 502 } else { 503 }))
      }
    }
  }
}

// La app distingue este 404 del de una ruta que no existe.
fn not_found() -> Fail {
  Fail::new(404, "player not found")
}
fn too_many() -> Fail {
  Fail::new(429, "too many requests")
}
fn unavailable(status: u16) -> Fail {
  Fail::new(status, "unavailable")
}

struct Ask {
  key: String,
  who: Who,
  full: bool,
  fresh: bool,
}

impl Ask {
  // None = no se le pregunta a Prime por eso.
  fn parse(query: &str) -> Option<Self> {
    let mut params = HashMap::new();
    for (k, v) in form_urlencoded::parse(query.as_bytes()) {
      params.entry(k.into_owned()).or_insert(v.into_owned());
    }
    let mut take = |k: &str| params.remove(k);
    let (id, name) = (take("id").unwrap_or_default(), take("name").unwrap_or_default());
    let (full, fresh) = (take("full").is_some(), take("fresh").is_some());
    let platform = take("platform").filter(|p| full && id.is_empty() && PLATFORMS.contains(&p.as_str()));
    let epic = id.get(..5).is_some_and(|p| p.eq_ignore_ascii_case("epic|"));
    if !(platform.is_some() || valid_id(&id)) || name.encode_utf16().count() > 64 || name.contains(char::is_control) || (name.is_empty() && !epic) {
      return None;
    }
    // Fuera de Epic se busca por nombre: con otro nombre, la respuesta puede ser otra.
    let player = match &platform {
      Some(platform) => format!("{platform}|{}", name.to_lowercase()),
      None if epic => id.clone(),
      None => format!("{id}|{name}"),
    };
    let key = if full { format!("full|{player}") } else { player };
    let who = match platform {
      Some(platform) => Who::Name { platform, name },
      None => Who::Id { primary_id: id, name },
    };
    Some(Self { key, who, full, fresh })
  }
}

// "Epic|abc-1_2|0"
fn valid_id(id: &str) -> bool {
  let parts: Vec<&str> = id.split('|').collect();
  let [platform, account, n] = parts[..] else { return false };
  let is = |s: &str, len: std::ops::RangeInclusive<usize>, ok: fn(&u8) -> bool| len.contains(&s.len()) && s.as_bytes().iter().all(ok);
  is(platform, 2..=12, u8::is_ascii_alphanumeric) && is(account, 1..=64, |b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-')) && is(n, 1..=2, u8::is_ascii_digit)
}

// En IPv6 cada casa tiene un /64 entero: se cuenta como una sola.
fn client_key(ip: &str) -> String {
  match ip.parse::<Ipv6Addr>() {
    Ok(v6) => v6.segments()[..4].iter().map(|s| format!("{s:x}")).collect::<Vec<_>>().join(":"),
    Err(_) => ip.into(),
  }
}

#[cfg(test)]
mod tests;
