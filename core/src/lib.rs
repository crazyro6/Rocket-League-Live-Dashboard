// Lee la partida y lleva la sesión, sin pantalla, red ni reloj propios: recibe los mensajes
// del juego y la hora, y devuelve lo que ha cambiado. En la app la usa src-tauri/src/live.rs;
// la demo de la web, compilada a WebAssembly (wasm.rs).
pub mod demo;
mod game;
mod history;
pub mod layout;
mod lookups;
pub mod overlay;
mod session;
#[cfg(target_arch = "wasm32")]
mod wasm;

use game::Game;
pub use game::{event_name, players_in};
use history::Imported;
pub use history::{Favorite, History};
use lookups::Lookups;
use overlay::Overlay;
pub use lookups::{Found, Lookup, NotFound};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use serde_json::{Value, json};
pub use session::Session;
use std::collections::BTreeMap;

const HOUR: i64 = 60 * session::MIN;
const LOG_LINES: usize = 7;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Who {
  pub primary_id: String,
  pub name: String,
}

// Lo que se guarda entre arranques (session.json). El historial va aparte.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Saved {
  pub session: Session,
  pub me: Who,           // el último que se detectó
  pub chosen_me: String, // «Soy yo», elegido a mano: manda sobre lo detectado
  pub idle_hours: f64,   // sin jugar, para dar la sesión por terminada; 0 = nunca
  pub overlay_hidden: [bool; 2], // ver overlay.rs
}

impl Default for Saved {
  fn default() -> Self {
    Self { session: Session::default(), me: Who::default(), chosen_me: String::new(), idle_hours: 2.0, overlay_hidden: [false; 2] }
  }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LogLine {
  at: i64,
  text: String,
}

// Lo que pide la ventana.
#[derive(Deserialize)]
#[serde(tag = "do", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Action {
  Prefs { me: String, idle_hours: f64 },
  ForgetMe,
  // El modo que se mira en el panel en esa partida; None, el detectado.
  Pick { number: u32, playlist: Option<i64> },
  Reset { feed: bool },
  Delete { id: i64 },
  Export {
    favorites: Vec<Favorite>,
    #[serde(default)]
    settings: Value,
  },
  Import { text: String },
}

// Lo que ha cambiado desde el último envío; lo demás no va.
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Patch {
  #[serde(skip_serializing_if = "Option::is_none")]
  connected: Option<bool>,
  // El último estado del juego, tal cual.
  #[serde(skip_serializing_if = "Option::is_none")]
  state: Option<Box<RawValue>>,
  #[serde(skip_serializing_if = "Option::is_none")]
  game: Option<GameView>,
  #[serde(skip_serializing_if = "Option::is_none")]
  me: Option<Who>,
  #[serde(skip_serializing_if = "Option::is_none")]
  profiles: Option<BTreeMap<String, Option<Value>>>, // null = no hay tal jugador
  #[serde(skip_serializing_if = "Option::is_none")]
  feed: Option<Vec<game::FeedItem>>,
  #[serde(skip_serializing_if = "Option::is_none")]
  session: Option<Session>,
  #[serde(skip_serializing_if = "Option::is_none")]
  history: Option<History>,
  #[serde(skip_serializing_if = "Option::is_none")]
  source: Option<lookups::Source>,
  #[serde(skip_serializing_if = "Option::is_none")]
  log: Option<Vec<LogLine>>,
}

impl Patch {
  pub fn is_empty(&self) -> bool {
    self.connected.is_none() && self.state.is_none() && self.game.is_none() && self.me.is_none() && self.profiles.is_none()
      && self.feed.is_none() && self.session.is_none() && self.history.is_none() && self.source.is_none() && self.log.is_none()
  }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct GameView {
  number: u32,             // sube con cada partida
  live: bool,              // jugando, y sin decidir
  playlist: Option<i64>,   // el modo detectado
}

#[derive(Clone, Copy, Default)]
struct Changed {
  connected: bool,
  state: bool,
  me: bool,
  profiles: bool,
  feed: bool,
  session: bool,
  history: bool,
  source: bool,
  log: bool,
}

const ALL: Changed = Changed { connected: true, state: true, me: true, profiles: true, feed: true, session: true, history: true, source: true, log: true };

pub struct Core {
  idle_hours: f64,
  connected: bool,
  game: Game,
  lookups: Lookups,
  session: Session,
  history: History,
  log: Vec<LogLine>,
  overlay: Overlay,
  sent_game: GameView,
  changed: Changed,
  save_session: bool,
  save_history: bool,
}

impl Core {
  pub fn new(saved: Saved, history: History, now: i64) -> Self {
    let session = if saved.session.started_at > 0 { saved.session } else { Session::new(now) };
    let mut core = Self {
      idle_hours: saved.idle_hours,
      connected: false,
      game: Game::new(saved.me, saved.chosen_me, session.mmr_active_playlist),
      lookups: Lookups::default(),
      session,
      history,
      log: vec![],
      overlay: Overlay::new(saved.overlay_hidden),
      sent_game: GameView::default(),
      changed: ALL,
      save_session: false,
      save_history: false,
    };
    core.touch(now);
    core
  }

  // --- Lo que entra ---
  // Un mensaje del juego, y cuándo llegó. Los UpdateState se juntan: cada uno lo trae todo, así
  // que hasta el siguiente envío (`take`) basta con leer el último.
  pub fn message(&mut self, raw: String, at: i64) {
    if event_name(&raw) == Some("UpdateState") {
      let players = players_in(&raw);
      if self.game.waiting.as_ref().is_some_and(|w| w.players != players) {
        self.read_state();
      }
      self.game.waiting = Some(game::Waiting { raw, at, players });
      return;
    }
    self.read_state();
    self.event(&raw, at);
  }

  // Lo mismo, de un mensaje grabado por una versión anterior. counted: ya se leyó entonces, y
  // solo sirve para reconstruir la partida (si estaba apuntada, no se repite).
  pub fn replay(&mut self, raw: &str, at: i64, counted: bool) {
    if event_name(raw) != Some("Mmr") {
      self.message(raw.into(), at);
    } else if !counted {
      self.read_state();
      self.replay_mmr(raw, at);
    }
  }

  pub fn set_connected(&mut self, connected: bool, at: i64) {
    self.message(json_event(if connected { "Connected" } else { "Disconnected" }), at);
  }

  // Tras un rato sin jugar, empieza una sesión nueva. La anterior ya está en el historial.
  pub fn touch(&mut self, at: i64) {
    if self.session.is_stale(at, (self.idle_hours * HOUR as f64) as i64) {
      self.reset(at);
    }
  }

  fn reset(&mut self, at: i64) {
    self.session = Session::new(at);
    self.session_changed();
  }

  fn session_changed(&mut self) {
    self.changed.session = true;
    self.save_session = true;
    if !self.session.history.is_empty() {
      self.history.save(&self.session);
      self.history_changed();
    }
  }

  fn history_changed(&mut self) {
    self.changed.history = true;
    self.save_history = true;
  }

  fn note(&mut self, at: i64, text: String) {
    self.log.push(LogLine { at, text });
    let extra = self.log.len().saturating_sub(LOG_LINES);
    self.log.drain(..extra);
    self.changed.log = true;
  }

  pub fn act(&mut self, action: Action, now: i64) -> Result<Value, String> {
    match action {
      Action::Prefs { me, idle_hours } => {
        if self.idle_hours != idle_hours {
          self.idle_hours = idle_hours;
          self.save_session = true;
        }
        if self.game.chosen_me != me {
          self.choose_me(me);
          self.save_session = true;
        }
        self.touch(now);
      }
      Action::ForgetMe => {
        self.game.forget_me();
        self.save_session = true;
      }
      Action::Pick { number, playlist } => self.overlay.pick = playlist.map(|mode| (number, mode)),
      Action::Reset { feed } => {
        self.reset(now);
        if feed {
          self.game.feed.clear();
          self.changed.feed = true;
        }
      }
      Action::Delete { id } => {
        self.history.delete(id);
        self.history_changed();
      }
      Action::Export { favorites, settings } => return Ok(json!(self.history.export(&favorites, &settings, now))),
      Action::Import { text } => {
        let Imported { added, favorites, settings } = self.history.import(&text)?;
        if added > 0 {
          self.history_changed();
        }
        return Ok(json!({ "added": added, "favorites": favorites, "settings": settings }));
      }
    }
    Ok(Value::Null)
  }

  // De una versión anterior, cuando la sesión en curso la guardaba la ventana. Lo que se haya
  // jugado mientras tanto manda.
  pub fn adopt(&mut self, old: Session, me: Who, now: i64) {
    if self.session.history.is_empty() && old.started_at > 0 {
      self.game.playlist = self.game.playlist.or(old.mmr_active_playlist);
      self.session = old;
      self.touch(now);
      self.changed.session = true;
    }
    self.game.remember_me(me);
    self.changed.me = true;
    self.save_session = true;
  }

  // --- Lo que sale ---
  // Lo que ha cambiado, o todo (una ventana nueva).
  pub fn take(&mut self, all: bool) -> Patch {
    self.read_state();
    let game = self.game.view();
    let c = if all { ALL } else { self.changed };
    let patch = Patch {
      connected: c.connected.then_some(self.connected),
      state: self.game.state.as_ref().filter(|_| c.state).map(|s| s.raw.clone()),
      game: (all || game != self.sent_game).then_some(game),
      me: c.me.then(|| self.game.me_view()),
      profiles: c.profiles.then(|| self.lookups.profiles.clone()),
      feed: c.feed.then(|| self.game.feed.iter().cloned().collect()),
      session: c.session.then(|| self.session.clone()),
      history: c.history.then(|| self.history.clone()),
      source: c.source.then(|| self.lookups.source.clone()),
      log: c.log.then(|| self.log.clone()),
    };
    self.sent_game = game;
    self.changed = Changed::default();
    patch
  }

  // Si hay algo que guardar: (session.json, sessions.json).
  pub fn take_files(&mut self) -> (Option<String>, Option<String>) {
    self.read_state();
    let session = std::mem::take(&mut self.save_session).then(|| {
      let saved = Saved { session: self.session.clone(), me: self.game.last_me.clone(), chosen_me: self.game.chosen_me.clone(), idle_hours: self.idle_hours, overlay_hidden: self.overlay.hidden };
      serde_json::to_string(&saved).unwrap_or_default()
    });
    (session, (std::mem::take(&mut self.save_history) && self.history.ready).then(|| self.history.to_file()))
  }

  // El historial no se ha podido guardar (o ya sí).
  pub fn saved(&mut self, error: Option<String>) {
    let error = error.unwrap_or_default();
    if self.history.error != error && self.history.ready {
      self.history.error = error;
      self.changed.history = true;
    }
  }

  pub fn save_error(&self) -> Option<&str> {
    Some(self.history.error.as_str()).filter(|e| !e.is_empty())
  }
}

fn json_event(name: &str) -> String {
  format!(r#"{{"Event":"{name}"}}"#)
}

#[cfg(test)]
mod tests;
