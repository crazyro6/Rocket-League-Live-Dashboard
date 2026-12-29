// A quién pedirle los rangos y cuándo. Aquí solo se decide: quien los pide (la app, o la demo
// con sus jugadores inventados) llama a `next_lookup` y contesta con `looked_up`.
use crate::Core;
use crate::game::is_bot;
use crate::session::MIN;
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};

// tracker.gg deja pasar una consulta suelta y bloquea las ráfagas.
const SPACING: i64 = 4000;
const RETRY: i64 = 20_000;
// Tu MMR cambia ~1 min después de cada partida: se mira cada tanto hasta que cambia o pasa esto.
const POLL: i64 = 45_000;
const POLL_FOR: i64 = 6 * MIN;
const MODES: [i64; 3] = [10, 11, 13]; // 1v1, 2v2, 3v3

#[derive(Clone, Debug, PartialEq)]
pub struct Lookup {
  pub primary_id: String,
  pub platform: String,
  pub identifier: String,
  pub name: String,
  pub fresh: bool,
}

pub struct Found {
  pub profile: Value,
  pub cached: bool, // no se ha preguntado a tracker.gg: el siguiente no tiene que esperar
}

pub struct NotFound {
  pub status: u16,
  pub message: String,
  pub retry_after: Option<u64>, // segundos
}

// Cómo va la fuente de rangos, para los avisos.
#[derive(Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Source {
  pub limited_until: i64,// tracker.gg nos hace esperar hasta entonces; 0 = va bien
  pub prime_error: String, // por qué nos rechaza Prime; "" = va bien
}

pub struct Lookups {
  pub profiles: BTreeMap<String, Option<Value>>,
  pub source: Source,
  pub spacing: i64,
  pub poll: i64,
  done: HashSet<String>, // en esta partida: ya hay perfil, o seguro que no existe
  retry_at: HashMap<String, i64>,
  wait_until: i64,
  busy: bool,
  mine_at: i64,        // cuándo se pidió el tuyo por última vez
  mine_is_fresh: bool, // ya se ha leído en esta partida
}

impl Default for Lookups {
  fn default() -> Self {
    Self {
      profiles: BTreeMap::new(), source: Source::default(), spacing: SPACING, poll: POLL, done: HashSet::new(), retry_at: HashMap::new(),
      wait_until: 0, busy: false, mine_at: 0, mine_is_fresh: false,
    }
  }
}

impl Lookups {
  // Ahora eres este: tu MMR se lee siempre recién pedido.
  pub fn new_me(&mut self, id: &str) {
    self.done.remove(id);
    self.retry_at.remove(id);
    self.mine_is_fresh = false;
  }
}

fn platform_of(id: &str) -> String {
  let platform = id.split('|').next().unwrap_or("").to_lowercase();
  match platform.as_str() {
    "playstation" | "ps4" | "ps5" => "psn".into(),
    "xboxone" | "xbl" => "xbox".into(),
    "nintendo" => "switch".into(),
    _ => platform,
  }
}

impl Lookup {
  // None = le faltan datos; ya los traerá otro estado.
  fn new(id: &str, name: &str, fresh: bool) -> Option<Self> {
    let platform = platform_of(id);
    // En Steam se busca por su número; en las demás, por el nombre.
    let number = id.split('|').nth(1).filter(|n| platform == "steam" && !n.is_empty());
    let identifier = number.unwrap_or(name).to_string();
    (!platform.is_empty() && !identifier.is_empty()).then(|| Self { primary_id: id.into(), platform, identifier, name: name.into(), fresh })
  }
}

impl Core {
  pub(crate) fn new_match_lookups(&mut self) {
    let lookups = &mut self.lookups;
    lookups.done.clear();
    lookups.retry_at.clear();
    lookups.wait_until = 0;
    lookups.mine_is_fresh = false;
    // En la bandeja la app vive semanas: solo se guardan los de la última partida.
    let me = &self.game.who_am_i().primary_id;
    let last = self.game.state.as_ref().map_or(&[][..], |s| s.players());
    lookups.profiles.retain(|id, _| id == me || last.iter().any(|p| p["PrimaryId"] == **id));
  }

  // De uno en uno, y tú el primero. window: hay una ventana donde enseñarlos; sin ella ni
  // overlay, basta con el tuyo, para apuntar el MMR.
  pub fn next_lookup(&mut self, now: i64, window: bool) -> Option<Lookup> {
    self.read_state();
    let everyone = window || self.overlay.needs_ranks();
    let lookups = &self.lookups;
    if lookups.busy || now < lookups.wait_until {
      return None;
    }
    let lookup = self.my_mmr_is_due(now).or_else(|| self.next_player(now, everyone))?;
    if lookup.primary_id == self.game.who_am_i().primary_id {
      self.lookups.mine_at = now;
    }
    self.lookups.busy = true;
    Some(lookup)
  }

  fn my_mmr_is_due(&self, now: i64) -> Option<Lookup> {
    let ended = self.session.history.iter().find(|m| m.awaits_mmr(now)).map(|m| m.ended_at)?;
    let me = self.game.who_am_i();
    if now - ended > POLL_FOR || now < self.lookups.mine_at.max(ended) + self.lookups.poll || is_bot(&me.primary_id) {
      return None;
    }
    Lookup::new(&me.primary_id, &me.name, true)
  }

  fn next_player(&self, now: i64, everyone: bool) -> Option<Lookup> {
    if !self.game.me_is_known() {
      return None; // para que tú vayas el primero
    }
    let me = &self.game.who_am_i().primary_id;
    let mut players: Vec<(&str, &str)> = self.game.state.as_ref()?.players().iter()
      .map(|p| (p["PrimaryId"].as_str().unwrap_or(""), p["Name"].as_str().unwrap_or("")))
      .filter(|(id, _)| !is_bot(id) && !self.lookups.done.contains(*id) && (everyone || id == me))
      .collect();
    players.sort_by_key(|(id, _)| id != me);
    let (id, name) = players.into_iter().find(|(id, _)| self.lookups.retry_at.get(*id).is_none_or(|at| now >= *at))?;
    Lookup::new(id, name, id == me)
  }

  pub fn looked_up(&mut self, lookup: &Lookup, result: Result<Found, NotFound>, now: i64) {
    let id = lookup.primary_id.clone();
    let lookups = &mut self.lookups;
    lookups.busy = false;
    let mut source = Source::default();
    match result {
      Ok(found) => {
        lookups.wait_until = if found.cached { 0 } else { now + lookups.spacing };
        lookups.done.insert(id.clone());
        let ratings = MODES.map(|mode| rating(&found.profile, mode));
        lookups.profiles.insert(id.clone(), Some(found.profile));
        self.changed.profiles = true;
        if lookup.fresh && id == self.game.who_am_i().primary_id {
          self.lookups.mine_is_fresh = true;
          self.read_my_mmr(ratings, now);
        }
      }
      Err(fail) => {
        let retry = fail.retry_after.filter(|s| *s > 0).map(|s| s as i64 * 1000);
        lookups.wait_until = now + retry.filter(|_| fail.status == 429).map_or(lookups.spacing, |ms| ms + 2000);
        source.limited_until = if fail.status == 429 { now + retry.unwrap_or(60_000) } else { lookups.source.limited_until };
        // Esto solo lo contesta Prime: token malo, permiso caducado o cuenta sin enlazar.
        if matches!(fail.status, 401 | 403 | 409) {
          source.prime_error = fail.message;
        }
        if fail.status == 404 {
          lookups.done.insert(id.clone());
          // Un "no existe" no pisa un perfil bueno de otra partida.
          lookups.profiles.entry(id).or_insert(None);
          self.changed.profiles = true;
        } else {
          lookups.retry_at.insert(id, now + retry.map_or(RETRY, |ms| ms + 2000));
          let status = if fail.status == 0 { "offline".into() } else { fail.status.to_string() };
          self.note(now, format!("Ranks {status}: {} ({}) — retrying later", lookup.identifier, lookup.platform));
        }
      }
    }
    if source != self.lookups.source {
      self.lookups.source = source;
      self.changed.source = true;
    }
  }

  // {"Event":"Mmr","Data":{"server":[rangos]}}: así apuntaba tu MMR hasta la 0.6.0 en la bandeja.
  pub(crate) fn replay_mmr(&mut self, raw: &str, at: i64) {
    let Ok(message) = serde_json::from_str::<Value>(raw) else { return };
    let profile = serde_json::json!({ "segments": message["Data"]["server"] });
    self.read_my_mmr(MODES.map(|mode| rating(&profile, mode)), at);
  }

  fn read_my_mmr(&mut self, ratings: [Option<i64>; 3], at: i64) {
    let mut changed = false;
    for (mode, mmr) in MODES.into_iter().zip(ratings) {
      changed |= mmr.is_some_and(|mmr| self.session.read_mmr(mode, mmr, at, self.game.playlist == Some(mode)));
    }
    if changed {
      self.session_changed();
    }
  }

  // Ya han entrado todos: si tu MMR se leyó antes, puede que el modo pareciera otro.
  pub(crate) fn playlist_settled(&mut self, at: i64) {
    let Some(mode) = self.game.playlist.filter(|_| self.lookups.mine_is_fresh) else { return };
    if let Some(mmr) = self.session.mmr_seen.get(&mode).copied() && self.session.read_mmr(mode, mmr, at, true) {
      self.session_changed();
    }
  }
}

fn rating(profile: &Value, mode: i64) -> Option<i64> {
  let segments = profile["segments"].as_array()?;
  let ranked = segments.iter().find(|s| s["type"] == "playlist" && s["attributes"]["playlistId"] == mode)?;
  ranked["stats"]["rating"]["value"].as_f64().map(|n| n.round() as i64)
}
