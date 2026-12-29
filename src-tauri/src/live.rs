// Lee el juego desde que se abre la app, haya ventana o no, y lleva la partida, la sesión y
// los rangos (core/). Con ventana, le manda cada poco lo que ha cambiado; sin ella (en la
// bandeja) sigue contando y guardando igual, así que no hace falta tener un WebView2 vivo.
use crate::ranks::Ranks;
use rl_core::overlay::{Config, Element, Item, Texts};
use rl_core::{Action, Core, Found, History, Lookup, NotFound, Patch, Saved, Session, Who};
use serde::Deserialize;
use serde_json::Value;
use serde_json::value::RawValue;
use std::io::{ErrorKind, Read};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::ipc::Channel;

fn now_ms() -> i64 {
  SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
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

// Se escribe aparte y se renombra: un corte a medias no estropea lo que había.
pub fn write_file(file: &Path, text: &str) -> std::io::Result<()> {
  let tmp = file.with_extension("tmp");
  std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, file))
}

// None = no existe. Un error de lectura es otra cosa: no se guarda nada encima.
fn read_file(file: &Path) -> Result<Option<String>, String> {
  match std::fs::read_to_string(file) {
    Ok(text) => Ok(Some(text)),
    Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
    Err(e) => Err(e.to_string()),
  }
}

// --- De la 0.6.0 y anteriores ---
// La sesión la guardaba la ventana (localStorage) y, lo jugado en la bandeja, pending.json.
// Si algo no se entiende, se empieza de cero: el historial va aparte.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Old {
  session: Value,
  me: Value,
}

#[derive(Deserialize)]
struct OldEntry {
  at: i64,
  msg: Box<RawValue>,
  sent: bool, // ya contado por una ventana
}

struct Inner {
  core: Core,
  sink: Option<Channel<Patch>>,
}

pub struct Live {
  inner: Mutex<Inner>,
  dir: PathBuf,
  // Primer arranque con esta versión: se espera a que la ventana traiga lo suyo.
  first_run: AtomicBool,
  // Pone el overlay encima del juego (overlay.rs).
  show: Box<dyn Fn(Vec<Element>) + Send + Sync>,
  pub interval_ms: AtomicU64,
  pub port: AtomicU16,
}

impl Live {
  // dir: la carpeta de datos de la app.
  pub fn new(dir: PathBuf, show: impl Fn(Vec<Element>) + Send + Sync + 'static) -> Self {
    let history = History::load(read_file(&dir.join("sessions.json")));
    let saved = read_file(&dir.join("session.json")).ok().flatten();
    let first_run = saved.is_none();
    let saved: Saved = saved.and_then(|text| serde_json::from_str(&text).map_err(|e| eprintln!("session.json: {e}")).ok()).unwrap_or_default();
    Self {
      inner: Mutex::new(Inner { core: Core::new(saved, history, now_ms()), sink: None }),
      dir,
      first_run: AtomicBool::new(first_run),
      show: Box::new(show),
      interval_ms: AtomicU64::new(250),
      port: AtomicU16::new(49123),
    }
  }

  // Tras cada cambio: guarda lo que toque y avisa a la ventana y al overlay.
  fn flush(&self, inner: &mut Inner) {
    let Inner { core, sink } = inner;
    let patch = sink.is_some().then(|| core.take(false));
    let (session, history) = core.take_files();
    if let Some(text) = session && let Err(e) = write_file(&self.dir.join("session.json"), &text) {
      eprintln!("session.json: {e}");
    }
    if let Some(text) = history {
      core.saved(write_file(&self.dir.join("sessions.json"), &text).err().map(|e| e.to_string()));
    }
    if let (Some(patch), Some(channel)) = (patch, &sink) && !patch.is_empty() && channel.send(patch).is_err() {
      *sink = None;
    }
    if let Some(elements) = core.take_overlay(now_ms()) {
      (self.show)(elements);
    }
  }

  // Una ventana nueva: primero lo recibe todo y, después, solo lo que cambie.
  pub fn attach(&self, channel: Channel<Patch>, old: Option<Old>) {
    let mut inner = self.inner.lock().unwrap();
    let now = now_ms();
    if self.first_run.load(Relaxed) {
      let old = old.unwrap_or_default();
      let session = serde_json::from_value::<Session>(old.session).unwrap_or_default();
      let me = serde_json::from_value::<Who>(old.me).unwrap_or_default();
      inner.core.adopt(session, me, now);
    }
    inner.core.touch(now);
    let _ = channel.send(inner.core.take(true));
    inner.sink = Some(channel);
    self.flush(&mut inner);
    drop(inner);
    self.first_run.store(false, Relaxed);
  }

  pub fn detach(&self) {
    self.inner.lock().unwrap().sink = None;
  }

  pub fn act(&self, action: Action) -> Result<Value, String> {
    let mut inner = self.inner.lock().unwrap();
    let importing = matches!(action, Action::Import { .. });
    let reply = inner.core.act(action, now_ms());
    self.flush(&mut inner);
    match inner.core.save_error() {
      Some(e) if importing => Err(e.into()),
      _ => reply,
    }
  }

  fn set_connected(&self, connected: bool) {
    let mut inner = self.inner.lock().unwrap();
    inner.core.set_connected(connected, now_ms());
    self.flush(&mut inner);
  }

  // --- Overlay ---
  pub fn set_overlay(&self, config: Option<Config>, texts: Texts) {
    let mut inner = self.inner.lock().unwrap();
    inner.core.set_overlay(config, texts);
    self.flush(&mut inner);
  }

  pub fn overlay_key(&self, layer: usize) {
    let mut inner = self.inner.lock().unwrap();
    inner.core.overlay_key(layer);
    self.flush(&mut inner);
  }

  pub fn overlay_sample(&self, item: &Item) -> Option<Element> {
    self.inner.lock().unwrap().core.overlay_sample(item)
  }

  // Lo que la versión anterior grabó en la bandeja y no llegó a contar.
  fn adopt_pending(&self) {
    let file = self.dir.join("pending.json");
    let Ok(Some(text)) = read_file(&file) else { return };
    let mut inner = self.inner.lock().unwrap();
    for entry in serde_json::from_str::<Vec<OldEntry>>(&text).unwrap_or_default() {
      inner.core.replay(entry.msg.get(), entry.at, entry.sent);
    }
    self.flush(&mut inner);
    if inner.core.save_error().is_none() {
      let _ = std::fs::remove_file(file);
    }
  }

  // --- Rangos ---
  // Para su propio hilo: los pide de uno en uno, según diga core.
  pub fn look_up(&self, ranks: &Ranks, token: impl Fn() -> String) {
    loop {
      let next = {
        let mut inner = self.inner.lock().unwrap();
        let window = inner.sink.is_some();
        inner.core.next_lookup(now_ms(), window)
      };
      let Some(lookup) = next else {
        std::thread::sleep(Duration::from_secs(1));
        continue;
      };
      let result = tauri::async_runtime::block_on(ranks.of_player(token(), &lookup));
      self.looked_up(&lookup, result);
    }
  }

  fn looked_up(&self, lookup: &Lookup, result: Result<Found, NotFound>) {
    let mut inner = self.inner.lock().unwrap();
    inner.core.looked_up(lookup, result, now_ms());
    self.flush(&mut inner);
  }

  // Para su propio hilo. Con el juego cerrado, Windows tarda en rechazar la conexión.
  pub fn run(&self) {
    for _ in 0..30 {
      if !self.first_run.load(Relaxed) {
        break;
      }
      std::thread::sleep(Duration::from_secs(1));
    }
    self.adopt_pending();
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
        Ok(n) => {
          let mut inner = self.inner.lock().unwrap();
          scanner.feed(&buf[..n], |msg| inner.core.message(msg, now_ms()));
        }
        Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
        Err(_) => break,
      }
      if last.elapsed().as_millis() as u64 >= self.interval_ms.load(Relaxed) {
        let mut inner = self.inner.lock().unwrap();
        // Sin nadie mirando no hay prisa.
        if inner.sink.is_some() || inner.core.overlay_is_on() || last.elapsed().as_secs() >= 1 {
          last = Instant::now();
          self.flush(&mut inner);
        }
      }
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde_json::json;
  use std::sync::Arc;

  #[test]
  fn splits_messages_however_they_arrive() {
    let stream = "\r\n{\n  \"Event\": \"A\", \"Data\": {\"Name\": \"ñ}{ \\\" x\"}\n}{\"Event\":\"B\"}\0{\"Event\":\"C\"}";
    for size in [1, 2, 7, 1000] {
      let mut scanner = Scanner::default();
      let mut out = vec![];
      for chunk in stream.as_bytes().chunks(size) {
        scanner.feed(chunk, |m| out.push(m));
      }
      assert_eq!(out.iter().map(|m| rl_core::event_name(m).unwrap()).collect::<Vec<_>>(), ["A", "B", "C"]);
      assert!(out[0].contains("ñ}{"));
      assert!(scanner.buf.is_empty());
    }
  }

  // Una carpeta de datos propia, y lo que va recibiendo la ventana.
  fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rl-live-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
  }
  fn open_window(live: &Live, old: Value) -> Arc<Mutex<Vec<Value>>> {
    let got = Arc::new(Mutex::new(vec![]));
    let out = got.clone();
    let channel = Channel::new(move |body| {
      if let tauri::ipc::InvokeResponseBody::Json(json) = body {
        out.lock().unwrap().push(serde_json::from_str(&json).unwrap());
      }
      Ok(())
    });
    live.attach(channel, serde_json::from_value(old).unwrap());
    got
  }
  fn messages() -> Vec<String> {
    let players = json!([{ "Name": "mia", "PrimaryId": "Epic|mia|0", "TeamNum": 0 }, { "Name": "leo", "PrimaryId": "Epic|leo|0", "TeamNum": 1 }]);
    let teams = json!([{ "TeamNum": 0, "Score": 2 }, { "TeamNum": 1, "Score": 1 }]);
    let state = json!({ "Players": players, "Game": { "Teams": teams } });
    [("MatchCreated", json!({})), ("RoundStarted", json!({})), ("UpdateState", state), ("MatchEnded", json!({}))].map(|(event, data)| format!(r#"{{"Event":"{event}","Data":{data}}}"#)).into()
  }
  fn play(live: &Live) {
    let mut inner = live.inner.lock().unwrap();
    for msg in messages() {
      inner.core.message(msg, now_ms());
    }
    live.flush(&mut inner);
  }

  #[test]
  fn what_is_played_in_the_tray_is_saved_and_shown_later() {
    let dir = folder("tray");
    let live = Live::new(dir.clone(), |_| {});
    play(&live);
    drop(live); // cierre a lo bruto: actualización, apagado…

    let live = Live::new(dir.clone(), |_| {});
    let got = open_window(&live, Value::Null);
    let first = got.lock().unwrap()[0].clone();
    assert_eq!(first["session"]["history"][0]["result"], "W");
    assert_eq!(first["history"]["sessions"][0]["matches"].as_array().unwrap().len(), 1);
    assert_eq!(first["me"]["name"], "mia");
    // Con ventana, le llega solo lo que cambia.
    live.act(Action::Reset { feed: true }).unwrap();
    let last = got.lock().unwrap().last().unwrap().clone();
    assert!(last["session"]["history"].as_array().unwrap().is_empty() && last.get("me").is_none());
    live.detach();
    let seen = got.lock().unwrap().len();
    play(&live);
    assert_eq!(got.lock().unwrap().len(), seen);
    let _ = std::fs::remove_dir_all(dir);
  }

  #[test]
  fn the_overlay_works_without_a_window() {
    let dir = folder("overlay");
    let shown = Arc::new(Mutex::new(vec![]));
    let out = shown.clone();
    let live = Live::new(dir.clone(), move |elements| out.lock().unwrap().push(elements.len()));
    let layer = json!({ "when": "key", "key": { "modifiers": 1, "vk": 80 }, "items": [{ "id": "a", "type": "session", "fields": [], "x": 0, "y": 0, "size": 1, "bg": 0 }] });
    live.set_overlay(serde_json::from_value(json!({ "inMenus": true, "small": layer, "full": layer })).unwrap(), Texts::default());
    live.overlay_key(0);
    live.overlay_key(0);
    assert_eq!(*shown.lock().unwrap(), [1, 0]);
    let _ = std::fs::remove_dir_all(dir);
  }

  #[test]
  fn updating_keeps_the_session_and_what_the_tray_had_recorded() {
    let dir = folder("update");
    let at = now_ms() - 60_000;
    let entries: Vec<_> = messages().iter().map(|m| format!(r#"{{"at":{at},"msg":{m},"players":null,"pinned":true,"sent":false,"starts_match":false}}"#)).collect();
    std::fs::write(dir.join("pending.json"), format!("[{}]", entries.join(","))).unwrap();
    let live = Live::new(dir.clone(), |_| {});
    let played = json!({ "id": "a", "startedAt": at - 9, "endedAt": at - 5, "blueScore": 1, "orangeScore": 0, "result": "W", "playlistId": 10, "stats": {}, "mmrDelta": 9, "mmr": 700 });
    let old = json!({ "session": { "startedAt": at - 9, "history": [played] }, "me": { "primaryId": "Epic|mia|0", "name": "mia" } });
    let got = open_window(&live, old.clone());
    live.adopt_pending();
    assert_eq!(got.lock().unwrap().last().unwrap()["session"]["history"].as_array().unwrap().len(), 2);
    assert!(!dir.join("pending.json").exists());
    drop(live);
    // La segunda vez ya no se le hace caso.
    let live = Live::new(dir.clone(), |_| {});
    live.act(Action::Reset { feed: false }).unwrap();
    let got = open_window(&live, old);
    assert!(got.lock().unwrap()[0]["session"]["history"].as_array().unwrap().is_empty());
    let _ = std::fs::remove_dir_all(dir);
  }

  #[test]
  fn an_odd_old_session_does_not_stop_the_app() {
    let dir = folder("odd");
    let live = Live::new(dir.clone(), |_| {});
    let got = open_window(&live, json!({ "session": { "startedAt": 5, "history": [null] }, "me": 7 }));
    assert!(got.lock().unwrap()[0]["session"]["history"].as_array().unwrap().is_empty());
    let _ = std::fs::remove_dir_all(dir);
  }

  #[test]
  fn an_unreadable_history_is_left_alone() {
    let dir = folder("broken");
    std::fs::write(dir.join("sessions.json"), "{roto").unwrap();
    let live = Live::new(dir.clone(), |_| {});
    play(&live);
    assert_eq!(std::fs::read_to_string(dir.join("sessions.json")).unwrap(), "{roto");
    let _ = std::fs::remove_dir_all(dir);
  }
}
