// Graba la partida desde que se abre la app, haya ventana o no. Con ventana, manda al
// front lo nuevo cada poco; sin ella (en la bandeja), lo guarda resumido, y al abrirla
// el front lo procesa todo con su hora original. Así en segundo plano no hace falta
// tener un WebView2 vivo.
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use std::io::{ErrorKind, Read};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU16, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::ipc::Channel;

pub fn now_ms() -> u64 {
  SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

// --- De bytes sueltos a mensajes JSON ---
// El juego no separa los mensajes de forma documentada: se cuentan llaves, saltándose
// las que van dentro de un texto (un nombre puede llevar "{").
#[derive(Default)]
struct Scanner {
  buf: Vec<u8>,
  pos: usize,
  start: usize,
  depth: u32,
  in_string: bool,
  escaped: bool,
}

impl Scanner {
  fn feed(&mut self, bytes: &[u8], mut on_message: impl FnMut(String)) {
    self.buf.extend_from_slice(bytes);
    while self.pos < self.buf.len() {
      let b = self.buf[self.pos];
      if self.depth > 0 && self.in_string {
        match b {
          _ if self.escaped => self.escaped = false,
          b'\\' => self.escaped = true,
          b'"' => self.in_string = false,
          _ => {}
        }
      } else if b == b'{' {
        if self.depth == 0 {
          self.start = self.pos;
        }
        self.depth += 1;
      } else if self.depth > 0 {
        match b {
          b'"' => self.in_string = true,
          b'}' => {
            self.depth -= 1;
            if self.depth == 0 {
              on_message(String::from_utf8_lossy(&self.buf[self.start..=self.pos]).into_owned());
            }
          }
          _ => {}
        }
      }
      self.pos += 1;
    }
    let done = if self.depth > 0 { self.start } else { self.buf.len() };
    self.buf.drain(..done);
    self.pos -= done;
    self.start = 0;
    if self.buf.len() > 4 * 1024 * 1024 {
      *self = Self::default(); // basura sin cerrar: se empieza de cero
    }
  }
}

// "UpdateState" en {"Event":"UpdateState",…}, con o sin espacios.
pub fn event_name(msg: &str) -> Option<&str> {
  let rest = msg.strip_prefix('{')?.trim_start().strip_prefix("\"Event\"")?.trim_start().strip_prefix(':')?.trim_start().strip_prefix('"')?;
  rest.split('"').next()
}

// Se escribe aparte y se renombra: un corte a medias no estropea lo que había.
pub fn write_file(file: &Path, text: &str) -> std::io::Result<()> {
  let tmp = file.with_extension("tmp");
  std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, file))
}

// --- El registro ---
#[derive(Serialize, Deserialize)]
struct Entry {
  at: u64,
  msg: Box<RawValue>,
  // Solo en los UpdateState: cuántos jugadores trae.
  players: Option<usize>,
  pinned: bool,
  sent: bool,
  starts_match: bool,
}

// Cada cuánto se conserva un estado aunque no cambie nada. El front decide quién eres
// por a quién sigue la cámara, y necesita varias muestras.
const SAMPLE_MS: u64 = 60_000;
const MAX_ENTRIES: usize = 20_000;

#[derive(Default)]
struct Log {
  entries: Vec<Entry>,
  last_pin: u64,
  // Para saber cuándo mirar el MMR sin ventana.
  match_start: u64,
  match_end: u64,
}

impl Log {
  fn push(&mut self, at: u64, msg: String) {
    let Some(event) = event_name(&msg) else { return };
    let mut players = None;
    let mut pinned = true;
    match event {
      "UpdateState" => {
        // Cada estado lo trae todo, así que basta el último; menos los que harán falta para
        // reconstruir la partida: el primero, los cambios de jugadores y una muestra por minuto.
        let count = msg.matches("PrimaryId").count();
        // Solo dentro de esta partida: el primer estado de cada una se queda siempre.
        let last = self.entries.iter().rposition(|e| e.players.is_some() || e.starts_match).filter(|&i| self.entries[i].players.is_some());
        let changed = last.is_none_or(|i| self.entries[i].players != Some(count));
        if let Some(i) = last && !self.entries[i].pinned {
          self.entries.remove(i);
        }
        players = Some(count);
        pinned = changed || at.saturating_sub(self.last_pin) >= SAMPLE_MS;
        if pinned {
          self.last_pin = at;
        }
      }
      "MatchCreated" | "Connected" => {
        // Lo anterior ya no se ve en pantalla: fuera, menos las partidas que tengan algo
        // sin entregar, que se guardan enteras para poder contarlas bien.
        self.pin_last_state();
        let keep = self.entries.iter().position(|e| !e.sent).unwrap_or(self.entries.len());
        let from = self.entries[..keep].iter().rposition(|e| e.starts_match).filter(|_| keep < self.entries.len());
        self.entries.drain(..from.unwrap_or(keep));
        self.match_start = at;
      }
      "MatchEnded" | "MatchDestroyed" => {
        self.pin_last_state(); // de él salen el marcador y las estadísticas
        self.match_end = at;
      }
      "MatchInitialized" | "RoundStarted" | "GoalScored" | "StatfeedEvent" | "Disconnected" | "Mmr" => {}
      _ => return, // toques de bola, reloj… no se usan
    }
    let starts_match = matches!(event, "MatchCreated" | "Connected");
    let Ok(msg) = RawValue::from_string(msg) else { return };
    self.entries.push(Entry { at, msg, players, pinned, sent: false, starts_match });
    if self.entries.len() > MAX_ENTRIES {
      self.entries.remove(0);
    }
  }

  fn pin_last_state(&mut self) {
    if let Some(e) = self.entries.iter_mut().rev().find(|e| e.players.is_some()) {
      e.pinned = true;
    }
  }

  // all: también lo ya enviado (marcado `old`), para que una ventana nueva reconstruya la partida.
  fn take(&mut self, all: bool) -> Vec<Message> {
    let out = self.entries.iter().filter(|e| all || !e.sent).map(|e| Message { at: e.at, old: e.sent, msg: e.msg.clone() }).collect();
    self.entries.iter_mut().for_each(|e| e.sent = true);
    out
  }
}

#[derive(Clone, Serialize)]
pub struct Message {
  at: u64,
  old: bool,
  msg: Box<RawValue>,
}

#[derive(Default)]
struct Inner {
  log: Log,
  sink: Option<Channel<Vec<Message>>>,
  // Desde cuándo es lo que se dio a la ventana actual y aún no ha dicho que está guardado.
  unconfirmed: Option<u64>,
  connected: bool,
}

impl Inner {
  // Sin ventana. Lo que no llegó a confirmar se le dará a la siguiente (el front no repite partidas).
  fn release(&mut self) {
    self.sink = None;
    if let Some(from) = self.unconfirmed.take() {
      self.log.entries.iter_mut().filter(|e| e.at >= from).for_each(|e| e.sent = false);
    }
  }
}

pub struct Recorder {
  inner: Mutex<Inner>,
  // Lo grabado sin ventana: si la app se cierra antes de abrirla, no se pierde.
  file: OnceLock<PathBuf>,
  pub interval_ms: AtomicU64,
  pub port: AtomicU16,
}

impl Recorder {
  pub fn new() -> Self {
    Self { inner: Mutex::default(), file: OnceLock::new(), interval_ms: AtomicU64::new(250), port: AtomicU16::new(49123) }
  }

  // Al arrancar, antes de que haya ventana.
  pub fn restore(&self, file: PathBuf) {
    let mut log = Log::default();
    if let Ok(text) = std::fs::read_to_string(&file) {
      match serde_json::from_str::<Vec<Entry>>(&text) {
        Ok(entries) => log.entries = entries,
        Err(e) => eprintln!("{}: {e}", file.display()),
      }
    }
    // Si acaba de terminar, aún se puede mirar su MMR.
    log.match_end = log.entries.iter().rev().find(|e| matches!(event_name(e.msg.get()), Some("MatchEnded" | "MatchDestroyed"))).map_or(0, |e| e.at);
    self.inner.lock().unwrap().log = log;
    let _ = self.file.set(file);
  }

  fn save(&self, log: &Log) {
    let Some(file) = self.file.get() else { return };
    if let Err(e) = serde_json::to_string(&log.entries).map_err(Into::into).and_then(|text| write_file(file, &text)) {
      eprintln!("{}: {e}", file.display());
    }
  }

  // La ventana ya tiene en el historial lo que recibió al abrirse.
  pub fn confirm(&self) {
    self.inner.lock().unwrap().unconfirmed = None;
    if let Some(file) = self.file.get() {
      let _ = std::fs::remove_file(file);
    }
  }

  // Devuelve si el juego está conectado ahora mismo.
  pub fn attach(&self, sink: Channel<Vec<Message>>) -> bool {
    let mut inner = self.inner.lock().unwrap();
    inner.release();
    inner.unconfirmed = inner.log.entries.iter().find(|e| !e.sent).map(|e| e.at);
    let _ = sink.send(inner.log.take(true));
    inner.sink = Some(sink);
    inner.connected
  }

  pub fn detach(&self) {
    self.inner.lock().unwrap().release();
  }

  pub fn push(&self, msg: String) {
    let worth_saving = matches!(event_name(&msg), Some("MatchEnded" | "MatchDestroyed" | "Mmr"));
    let mut inner = self.inner.lock().unwrap();
    inner.log.push(now_ms(), msg);
    if worth_saving && inner.sink.is_none() {
      self.save(&inner.log);
    }
  }

  fn set_connected(&self, connected: bool) {
    self.inner.lock().unwrap().connected = connected;
    self.push(format!(r#"{{"Event":"{}"}}"#, if connected { "Connected" } else { "Disconnected" }));
    self.flush();
  }

  pub fn connected(&self) -> bool {
    self.inner.lock().unwrap().connected
  }

  fn flush(&self) {
    let mut inner = self.inner.lock().unwrap();
    let Some(sink) = inner.sink.clone() else { return };
    let batch = inner.log.take(false);
    if !batch.is_empty() && sink.send(batch).is_err() {
      inner.sink = None;
    }
  }

  // (inicio, fin) de la última partida, o None si hay ventana: entonces el MMR lo mira el front.
  pub fn unattended_match(&self) -> Option<(u64, u64)> {
    let inner = self.inner.lock().unwrap();
    inner.sink.is_none().then_some((inner.log.match_start, inner.log.match_end))
  }

  // Para su propio hilo. Con el juego cerrado, Windows tarda en rechazar la conexión.
  pub fn run(&self) {
    loop {
      let port = self.port.load(Relaxed);
      match TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], port)), Duration::from_millis(500)) {
        Ok(socket) => {
          self.set_connected(true);
          self.read(socket, port);
          self.set_connected(false);
          std::thread::sleep(Duration::from_secs(2));
        }
        Err(_) => std::thread::sleep(Duration::from_secs(3)),
      }
    }
  }

  fn read(&self, mut socket: TcpStream, port: u16) {
    // Para mandar lo que quede aunque el juego se calle, y notar un cambio de puerto.
    let _ = socket.set_read_timeout(Some(Duration::from_millis(200)));
    let mut buf = vec![0u8; 64 * 1024];
    let mut scanner = Scanner::default();
    let mut last = Instant::now();
    while self.port.load(Relaxed) == port {
      // Se lee siempre al momento, aunque se mande agrupado: si se llenara el búfer del
      // socket, el juego tendría que esperar por nosotros.
      match socket.read(&mut buf) {
        Ok(0) => break,
        Ok(n) => scanner.feed(&buf[..n], |msg| self.push(msg)),
        Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
        Err(_) => break,
      }
      if last.elapsed().as_millis() as u64 >= self.interval_ms.load(Relaxed) {
        last = Instant::now();
        self.flush();
      }
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn state(players: usize, n: u32) -> String {
    let list = vec![r#"{"PrimaryId":"Epic|x|0"}"#; players].join(",");
    format!(r#"{{"Event":"UpdateState","Data":{{"n":{n},"Players":[{list}]}}}}"#)
  }
  fn event(name: &str) -> String {
    format!(r#"{{"Event":"{name}","Data":{{}}}}"#)
  }
  // "U3" = UpdateState n=3; el resto, por su nombre.
  fn names(batch: &[Message]) -> Vec<String> {
    batch.iter().map(|m| {
      let v: serde_json::Value = serde_json::from_str(m.msg.get()).unwrap();
      if v["Event"] == "UpdateState" { format!("U{}", v["Data"]["n"]) } else { v["Event"].as_str().unwrap().into() }
    }).collect()
  }

  #[test]
  fn splits_messages_however_they_arrive() {
    let stream = "\r\n{\n  \"Event\": \"A\", \"Data\": {\"Name\": \"ñ}{ \\\" x\"}\n}{\"Event\":\"B\"}\0{\"Event\":\"C\"}";
    for size in [1, 2, 7, 1000] {
      let mut scanner = Scanner::default();
      let mut out = vec![];
      for chunk in stream.as_bytes().chunks(size) {
        scanner.feed(chunk, |m| out.push(m));
      }
      assert_eq!(out.iter().map(|m| event_name(m).unwrap()).collect::<Vec<_>>(), ["A", "B", "C"]);
      assert!(out[0].contains("ñ}{"));
      assert!(scanner.buf.is_empty());
    }
  }

  #[test]
  fn keeps_only_what_rebuilds_the_match() {
    let mut log = Log::default();
    log.push(0, event("MatchCreated"));
    log.push(1, state(1, 1));
    log.push(2, state(4, 2)); // cambian los jugadores: se queda
    log.push(3, state(4, 3));
    log.push(4, event("GoalScored"));
    log.push(5, event("BallHit"));
    log.push(6, state(4, 4));
    log.push(SAMPLE_MS + 10, state(4, 5)); // muestra por minuto
    log.push(SAMPLE_MS + 11, state(4, 6));
    log.push(SAMPLE_MS + 12, event("MatchEnded"));
    log.push(SAMPLE_MS + 13, state(4, 7)); // podio: no pisa el estado final
    assert_eq!(names(&log.take(false)), ["MatchCreated", "U1", "U2", "GoalScored", "U5", "U6", "MatchEnded", "U7"]);
    assert_eq!(log.match_end, SAMPLE_MS + 12);

    // Otra partida con los mismos jugadores, y dos se van: se sabe que hubo cuatro.
    log.push(SAMPLE_MS + 20, event("MatchCreated"));
    log.push(SAMPLE_MS + 21, state(4, 8));
    log.push(SAMPLE_MS + 22, state(4, 9));
    log.push(SAMPLE_MS + 23, state(2, 10));
    log.push(SAMPLE_MS + 24, state(2, 11));
    log.push(SAMPLE_MS + 25, event("MatchEnded"));
    assert_eq!(names(&log.take(false)), ["MatchCreated", "U8", "U10", "U11", "MatchEnded"]);
  }

  #[test]
  fn a_new_window_gets_the_whole_match_and_knows_what_is_old() {
    let mut log = Log::default();
    log.push(0, event("MatchCreated"));
    log.push(1, state(2, 1));
    assert_eq!(names(&log.take(false)), ["MatchCreated", "U1"]);
    log.push(2, event("MatchEnded"));
    let all = log.take(true);
    assert_eq!(names(&all), ["MatchCreated", "U1", "MatchEnded"]);
    assert_eq!(all.iter().map(|m| m.old).collect::<Vec<_>>(), [true, true, false]);
    // Partida nueva con todo entregado: la anterior se suelta.
    log.push(3, event("MatchCreated"));
    log.push(4, state(2, 5));
    assert_eq!(names(&log.take(true)), ["MatchCreated", "U5"]);
    // Se cierra la ventana a mitad y acaba: queda entera, aunque empiecen otras.
    log.push(5, event("MatchEnded"));
    log.push(6, event("MatchCreated"));
    log.push(7, event("MatchCreated"));
    let all = log.take(true);
    assert_eq!(names(&all), ["MatchCreated", "U5", "MatchEnded", "MatchCreated", "MatchCreated"]);
    assert_eq!(all.iter().map(|m| m.old).collect::<Vec<_>>(), [true, true, false, false, false]);
  }
  // Lo que recibe una ventana al abrirse: (nombre, ya contado).
  fn open_window(recorder: &Recorder) -> String {
    let got = std::sync::Arc::new(Mutex::new(String::new()));
    let out = got.clone();
    recorder.attach(Channel::new(move |body| {
      if let tauri::ipc::InvokeResponseBody::Json(json) = body {
        *out.lock().unwrap() = json;
      }
      Ok(())
    }));
    let batch: Vec<serde_json::Value> = serde_json::from_str(&got.lock().unwrap()).unwrap();
    batch.iter().map(|m| format!("{}{}", m["msg"]["Event"].as_str().unwrap(), if m["old"] == true { "(old)" } else { "" })).collect::<Vec<_>>().join(" ")
  }

  #[test]
  fn what_the_tray_records_survives_a_restart_until_the_window_saves_it() {
    let file = std::env::temp_dir().join(format!("rl-pending-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&file);
    let start = || {
      let recorder = Recorder::new();
      recorder.restore(file.clone());
      recorder
    };
    let app = start();
    app.push(event("MatchCreated"));
    app.push(state(2, 1));
    assert!(!file.exists()); // a medias no se escribe
    app.push(event("MatchEnded"));
    drop(app); // cierre a lo bruto: actualización, apagado…

    let app = start();
    assert!(app.unattended_match().unwrap().1 > 0);
    assert_eq!(open_window(&app), "MatchCreated UpdateState MatchEnded");
    app.detach(); // la ventana se cierra sin confirmar
    assert_eq!(open_window(&app), "MatchCreated UpdateState MatchEnded");
    drop(app); // o se cierra la app

    let app = start();
    assert_eq!(open_window(&app), "MatchCreated UpdateState MatchEnded");
    app.confirm();
    assert!(!file.exists());
    app.push(event("MatchEnded")); // con ventana, lo guarda ella
    assert!(!file.exists());
    app.detach();
    app.push(event(r#"Mmr"#));
    assert_eq!(open_window(&start()), "MatchCreated(old) UpdateState(old) MatchEnded(old) MatchEnded Mmr");

    std::fs::write(&file, "{roto").unwrap();
    assert_eq!(open_window(&start()), "");
    let _ = std::fs::remove_file(&file);
  }
}
