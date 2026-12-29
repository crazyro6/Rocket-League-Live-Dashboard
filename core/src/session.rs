// La sesión en curso: partidas, MMR y totales. Al cambiar se copia al historial (history.rs).
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::BTreeMap;

pub const MIN: i64 = 60_000;
// El MMR de una partida se espera un rato; después se da por perdido (casual, o la fuente
// de rangos no llegó a enseñar el cambio).
const MMR_PENDING: i64 = 10 * MIN;
// Una partida nunca mueve el MMR más que esto. Un salto mayor es que se partía de una lectura
// vieja: se corrige el MMR, pero no se le apunta a ninguna partida.
const MAX_MATCH_DELTA: i64 = 50;
const SERIES_MAX: usize = 60;

// En JSON pueden venir con decimales (900.0).
pub fn num<'de, D: Deserializer<'de>>(d: D) -> Result<i64, D::Error> {
  f64::deserialize(d).map(|n| n.round() as i64)
}
fn optional<'de, D: Deserializer<'de>>(d: D) -> Result<Option<i64>, D::Error> {
  Ok(Option::<f64>::deserialize(d)?.map(|n| n.round() as i64))
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub enum Outcome {
  W,
  L,
}

// Cualquier otra cosa es "no se sabe".
fn outcome<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Outcome>, D::Error> {
  Ok(match serde_json::Value::deserialize(d)?.as_str() {
    Some("W") => Some(Outcome::W),
    Some("L") => Some(Outcome::L),
    _ => None,
  })
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stats {
  #[serde(deserialize_with = "num")]
  pub goals: i64,
  #[serde(deserialize_with = "num")]
  pub assists: i64,
  #[serde(deserialize_with = "num")]
  pub saves: i64,
  #[serde(deserialize_with = "num")]
  pub shots: i64,
  #[serde(deserialize_with = "num")]
  pub score: i64,
  #[serde(deserialize_with = "num")]
  pub demos: i64,
  #[serde(deserialize_with = "num")]
  pub mvps: i64,
}

impl Stats {
  fn add(&mut self, other: &Stats) {
    self.goals += other.goals;
    self.assists += other.assists;
    self.saves += other.saves;
    self.shots += other.shots;
    self.score += other.score;
    self.demos += other.demos;
    self.mvps += other.mvps;
  }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Match {
  pub id: String,
  #[serde(default, deserialize_with = "num")]
  pub started_at: i64,
  #[serde(deserialize_with = "num")]
  pub ended_at: i64,
  #[serde(deserialize_with = "num")]
  pub blue_score: i64,
  #[serde(deserialize_with = "num")]
  pub orange_score: i64,
  #[serde(default, deserialize_with = "outcome")]
  pub result: Option<Outcome>,
  #[serde(default, deserialize_with = "optional")]
  pub playlist_id: Option<i64>,
  #[serde(default)]
  pub stats: Stats,
  #[serde(default, deserialize_with = "optional")]
  pub mmr_delta: Option<i64>,
  #[serde(default, deserialize_with = "optional", skip_serializing_if = "Option::is_none")]
  pub mmr: Option<i64>,
}

impl Match {
  pub fn awaits_mmr(&self, at: i64) -> bool {
    self.mmr_delta.is_none() && self.playlist_id.is_some() && self.result.is_some() && at - self.ended_at < MMR_PENDING
  }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Track {
  #[serde(deserialize_with = "num")]
  pub start: i64,
  #[serde(deserialize_with = "num")]
  pub current: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Session {
  #[serde(deserialize_with = "num")]
  pub started_at: i64,
  pub history: Vec<Match>, // la más reciente primero
  pub mmr_session: BTreeMap<i64, Track>,
  pub mmr_active_playlist: Option<i64>,
  pub session_stats: Stats,
  pub mmr_series: BTreeMap<i64, Vec<i64>>,
  pub mmr_seen: BTreeMap<i64, i64>, // última lectura de cada modo, jugado o no
}

impl Session {
  pub fn new(at: i64) -> Self {
    Self { started_at: at, ..Self::default() }
  }

  // idle: rato sin jugar que da la sesión por terminada; 0 = nunca.
  pub fn is_stale(&self, at: i64, idle: i64) -> bool {
    idle > 0 && self.history.first().is_some_and(|last| at - last.ended_at > idle)
  }

  pub fn add(&mut self, m: Match) {
    // Una sesión empieza con su primera partida, no al abrir la app.
    if self.history.is_empty() {
      self.started_at = m.started_at;
    }
    self.session_stats.add(&m.stats);
    self.history.insert(0, m);
  }

  // El MMR que se sabe de ese modo es de antes de su última partida.
  pub fn mmr_is_old(&self, playlist: i64, at: i64) -> bool {
    self.history.iter().find(|m| m.playlist_id == Some(playlist)).is_some_and(|m| m.awaits_mmr(at))
  }

  // Lectura del MMR de un modo a la hora `at`; si cambia, se le apunta a su partida.
  // active: es el modo que se juega. Devuelve si hay algo que guardar.
  pub fn read_mmr(&mut self, playlist: i64, mmr: i64, at: i64, active: bool) -> bool {
    if mmr <= 0 {
      return false;
    }
    let seen = self.mmr_seen.insert(playlist, mmr);
    let switched = active && self.mmr_active_playlist != Some(playlist);
    let mut track = self.mmr_session.get(&playlist).copied();
    if track.map_or(!active && seen == Some(mmr), |t| t.current == mmr) {
      if switched {
        self.mmr_active_playlist = Some(playlist);
      }
      return switched || seen != Some(mmr);
    }
    // El MMR llega ~1 min después, así que es de la partida más nueva de ese modo que lo espera.
    // Las anteriores sin resolver (casuales, que nunca lo cambian) ya han caducado.
    let pending = self.history.iter_mut().find(|m| m.playlist_id == Some(playlist) && m.awaits_mmr(at));
    if track.is_none() {
      // Un modo que no se ha jugado en esta sesión: solo se recuerda.
      if !active && pending.is_none() {
        return true;
      }
      // Primera partida del modo, y ya ha terminado: se parte de la lectura anterior.
      if pending.is_some() {
        track = seen.map(|seen| Track { start: seen, current: seen });
      }
    }
    let delta = track.map_or(0, |t| mmr - t.current);
    if delta != 0 && delta.abs() <= MAX_MATCH_DELTA && let Some(m) = pending {
      m.mmr_delta = Some(delta);
      m.mmr = Some(mmr);
      // Solo sube si ganas, así que decide el resultado: si un rival abandona ganando, el
      // marcador dice derrota y el juego cuenta victoria.
      m.result = Some(if delta > 0 { Outcome::W } else { Outcome::L });
    }
    let series = self.mmr_series.entry(playlist).or_default();
    if series.is_empty() && let Some(t) = track {
      series.push(t.start);
    }
    series.push(mmr);
    let extra = series.len().saturating_sub(SERIES_MAX);
    series.drain(..extra);
    self.mmr_session.insert(playlist, Track { start: track.map_or(mmr, |t| t.start), current: mmr });
    if active {
      self.mmr_active_playlist = Some(playlist);
    }
    true
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  const T: i64 = 1_800_000_000_000;
  const HALF: i64 = MIN / 2;

  fn play(s: &mut Session, end: i64, playlist: i64) {
    let stats = Stats { goals: 1, ..Stats::default() };
    s.add(Match { id: end.to_string(), started_at: end - 6 * MIN, ended_at: end, blue_score: 0, orange_score: 3, result: Some(Outcome::L), playlist_id: Some(playlist), stats, mmr_delta: None, mmr: None });
  }

  #[test]
  fn each_mmr_change_goes_to_its_match() {
    let mut s = Session::new(T);
    s.read_mmr(11, 1000, T, true);
    play(&mut s, T + 10 * MIN, 11);
    assert!(!s.read_mmr(11, 1000, T + 10 * MIN + HALF, true)); // todavía no ha cambiado
    assert!(s.read_mmr(11, 1009, T + 11 * MIN, true));
    assert_eq!(s.started_at, T + 4 * MIN);
    assert_eq!((s.history[0].mmr_delta, s.history[0].mmr, s.history[0].result), (Some(9), Some(1009), Some(Outcome::W))); // el rival abandonó: subió
    assert_eq!(s.mmr_session[&11], Track { start: 1000, current: 1009 });
    assert_eq!(s.session_stats.goals, 1);

    // El MMR del modo anterior llega aunque ya se juegue a otro.
    s.read_mmr(10, 700, T + 12 * MIN, true);
    play(&mut s, T + 20 * MIN, 11);
    s.read_mmr(11, 1000, T + 21 * MIN, false);
    assert_eq!((s.history[0].mmr_delta, s.mmr_active_playlist), (Some(-9), Some(10)));
    s.read_mmr(13, 900, T + 21 * MIN, false); // modo sin jugar: solo se recuerda
    assert!(!s.mmr_session.contains_key(&13));

    // Un modo que se juega por primera vez, leído antes de jugarlo.
    s.read_mmr(13, 850, T + 22 * MIN, false);
    play(&mut s, T + 27 * MIN, 13);
    s.read_mmr(13, 841, T + 28 * MIN, false);
    assert_eq!(s.history[0].mmr_delta, Some(-9));
    assert_eq!((s.mmr_session[&13], &s.mmr_series[&13][..]), (Track { start: 850, current: 841 }, &[850, 841][..]));

    // Un salto demasiado grande para una sola partida.
    play(&mut s, T + 30 * MIN, 11);
    s.read_mmr(11, 1200, T + 31 * MIN, true);
    assert_eq!((s.history[0].mmr_delta, s.mmr_session[&11].current), (None, 1200));

    // De vuelta a un modo ya jugado, sin que haya cambiado: el panel enseña ese.
    assert!(s.read_mmr(10, 700, T + 32 * MIN, true));
    assert_eq!(s.mmr_active_playlist, Some(10));
  }

  #[test]
  fn a_long_break_ends_the_session() {
    let mut s = Session::new(T);
    assert!(!s.is_stale(T + 99 * 60 * MIN, 120 * MIN)); // sin partidas no hay nada que terminar
    play(&mut s, T + 30 * MIN, 11);
    assert!(!s.is_stale(T + 150 * MIN, 120 * MIN));
    assert!(s.is_stale(T + 151 * MIN, 120 * MIN));
    assert!(!s.is_stale(T + 999 * MIN, 0));
  }
}
