// Historial de sesiones, terminadas y en curso, de la más antigua a la más nueva. Va en
// sessions.json, y la copia de seguridad lleva lo mismo más los favoritos y los
// ajustes de la ventana, que aquí no se miran (src/backup.js).
use crate::session::{Match, Session, Track, num};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Record {
  #[serde(deserialize_with = "num")]
  pub id: i64,
  #[serde(deserialize_with = "num")]
  pub started_at: i64,
  #[serde(deserialize_with = "num")]
  pub ended_at: i64,
  #[serde(default)]
  pub mmr: BTreeMap<i64, Track>, // por modo
  pub matches: Vec<Match>,       // de la más antigua a la más nueva
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Favorite {
  primary_id: String,
  name: String,
}

impl Favorite {
  fn is_valid(&self) -> bool {
    // "Epic|abc-1_2|0", o de otra plataforma quien no tiene cuenta de Epic enlazada.
    let parts: Vec<&str> = self.primary_id.split('|').collect();
    let [platform, id, n] = parts[..] else { return false };
    (2..=12).contains(&platform.len()) && platform.bytes().all(|b| b.is_ascii_alphanumeric())
      && (1..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
      && (1..=2).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit())
      && (1..=64).contains(&self.name.encode_utf16().count())
  }
}

#[derive(Deserialize)]
struct File {
  version: i64,
  sessions: Vec<Record>,
  #[serde(default)] // hasta la 0.5.0, las copias iban sin favoritos
  favorites: Vec<Favorite>,
  #[serde(default)] // hasta la 0.6.0, sin ajustes
  settings: Value,
}

// Lo que ha entrado de una copia: cuántas sesiones, y lo que le toca poner a la ventana.
#[derive(Debug, PartialEq)]
pub struct Imported {
  pub added: usize,
  pub favorites: Vec<Favorite>,
  pub settings: Value,
}

#[derive(Clone, Default, Serialize)]
pub struct History {
  pub sessions: Vec<Record>,
  pub ready: bool, // false: no se ha podido leer, y no se guarda nada encima
  pub error: String,
}

impl History {
  // None = todavía no hay archivo.
  pub fn load(text: Result<Option<String>, String>) -> Self {
    let sessions = text.and_then(|text| match text {
      Some(text) => serde_json::from_str::<File>(&text).map(|f| f.sessions).map_err(|e| e.to_string()),
      None => Ok(vec![]),
    });
    match sessions {
      Ok(sessions) => Self { sessions, ready: true, error: String::new() },
      Err(error) => Self { error, ..Self::default() },
    }
  }

  pub fn to_file(&self) -> String {
    json!({ "version": 1, "sessions": self.sessions }).to_string()
  }

  pub fn is_saved(&self, match_id: &str) -> bool {
    self.sessions.iter().any(|s| s.matches.iter().any(|m| m.id == match_id))
  }

  // Guarda la sesión en curso, o la pone al día.
  pub fn save(&mut self, session: &Session) {
    let Some(last) = session.history.first().filter(|_| self.ready) else { return };
    self.put(Record {
      id: session.started_at,
      started_at: session.started_at,
      ended_at: last.ended_at,
      mmr: session.mmr_session.clone(),
      matches: session.history.iter().rev().cloned().collect(),
    });
    self.sort();
  }

  fn put(&mut self, record: Record) {
    match self.sessions.iter_mut().find(|s| s.id == record.id) {
      Some(old) => *old = record,
      None => self.sessions.push(record),
    }
  }

  fn sort(&mut self) {
    self.sessions.sort_by_key(|s| s.started_at);
  }

  pub fn delete(&mut self, id: i64) {
    self.sessions.retain(|s| s.id != id);
  }

  // --- Copia de seguridad ---
  pub fn export(&self, favorites: &[Favorite], settings: &Value, now: i64) -> String {
    let backup = json!({ "app": "rl-match-pulse", "version": 1, "exportedAt": now, "sessions": self.sessions, "favorites": favorites, "settings": settings });
    serde_json::to_string_pretty(&backup).unwrap_or_default()
  }

  // Suma lo que falte; de una sesión que ya está, se queda la que tenga más partidas. Si algo
  // del archivo no cuadra, no entra nada.
  pub fn import(&mut self, text: &str) -> Result<Imported, String> {
    let file: File = serde_json::from_str(text).map_err(|e| e.to_string())?;
    if file.version != 1 || file.sessions.iter().any(|s| s.matches.is_empty()) || !file.favorites.iter().all(Favorite::is_valid) {
      return Err("unknown format".into());
    }
    let mut added = 0;
    for record in file.sessions {
      if self.sessions.iter().any(|s| s.id == record.id && s.matches.len() >= record.matches.len()) {
        continue;
      }
      self.put(record);
      added += 1;
    }
    self.sort();
    Ok(Imported { added, favorites: file.favorites, settings: file.settings })
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn game(id: &str) -> Value {
    json!({ "id": id, "startedAt": 1, "endedAt": 2, "blueScore": 3, "orangeScore": 1, "result": "W", "playlistId": 11, "stats": { "goals": 2, "assists": 0, "saves": 1, "shots": 4, "score": 500, "demos": 0, "mvps": 1 }, "mmrDelta": 9, "mmr": 1009 })
  }
  fn session(id: i64, matches: &[&str]) -> Value {
    let matches: Vec<_> = matches.iter().map(|id| game(id)).collect();
    json!({ "id": id, "startedAt": id, "endedAt": id + 1, "mmr": { "11": { "start": 1000, "current": 1009 } }, "matches": matches })
  }
  fn with(patch: Value) -> Value {
    let mut s = session(40, &["x"]);
    s["matches"][0].as_object_mut().unwrap().extend(patch.as_object().unwrap().clone());
    s
  }
  fn file(sessions: Value) -> String {
    json!({ "version": 1, "sessions": sessions }).to_string()
  }
  fn history() -> History {
    History::load(Ok(Some(file(json!([session(20, &["a", "b"])])))))
  }
  fn ids(h: &History) -> Vec<(i64, usize)> {
    h.sessions.iter().map(|s| (s.id, s.matches.len())).collect()
  }

  #[test]
  fn a_backup_brings_everything_back_on_another_pc() {
    let favorites = ["Epic|abc|0", "Steam|765|0"].map(|id| Favorite { primary_id: id.into(), name: "Amigo".into() }).to_vec();
    let settings = json!({ "app": { "overlay": { "on": true } } });
    let mut other = History::load(Ok(None));
    assert_eq!(other.import(&history().export(&favorites, &settings, 5)), Ok(Imported { added: 1, favorites, settings }));
    assert_eq!(other.sessions, history().sessions);
    // Y el archivo es el de siempre.
    assert_eq!(serde_json::from_str::<Value>(&history().to_file()).unwrap(), json!({ "version": 1, "sessions": [session(20, &["a", "b"])] }));
  }

  #[test]
  fn importing_adds_what_is_missing_and_never_deletes() {
    let mut h = history();
    let backup = file(json!([session(30, &["d"]), session(10, &["c"]), session(20, &["a"])]));
    assert_eq!(h.import(&backup), Ok(Imported { added: 2, favorites: vec![], settings: Value::Null })); // de antes de los favoritos
    assert_eq!(ids(&h), [(10, 1), (20, 2), (30, 1)]); // la 20 tenía más partidas aquí
    assert_eq!(h.import(&backup).unwrap().added, 0);
    assert!(h.is_saved("c") && !h.is_saved("z"));
    h.delete(20);
    assert_eq!(ids(&h), [(10, 1), (30, 1)]);
  }

  #[test]
  fn a_file_that_is_not_a_backup_changes_nothing() {
    let mut h = history();
    let mut bad = vec![String::new(), "hola".into(), "null".into(), "{}".into(), r#"{"version":2,"sessions":[]}"#.into()];
    bad.extend([json!([null]), json!([session(40, &[])]), json!([session(40, &["x"]), { "id": "41" }]), json!([with(json!({ "mmrDelta": "<b>" }))]), json!([with(json!({ "stats": null }))])].map(file));
    let long = "a".repeat(65);
    for favorites in [json!({}), json!([null]), json!([{ "primaryId": "Epic|a|0" }]), json!([{ "primaryId": "../x", "name": "a" }]), json!([{ "primaryId": "Epic|a|0", "name": long }])] {
      bad.push(json!({ "version": 1, "sessions": [session(40, &["x"])], "favorites": favorites }).to_string());
    }
    for text in bad {
      assert!(h.import(&text).is_err(), "{text}");
    }
    assert_eq!(ids(&h), [(20, 2)]);
    h.import(&file(json!([with(json!({ "result": "draw", "extra": "<b>" }))]))).unwrap();
    assert_eq!(h.sessions[1].matches[0].result, None);
    assert!(!h.to_file().contains("extra"));
  }

  #[test]
  fn an_unreadable_file_is_never_written_over() {
    for text in [Err("denied".into()), Ok(Some("{roto".into()))] {
      let mut h = History::load(text);
      assert!(!h.ready && !h.error.is_empty());
      let mut s = Session::new(1);
      s.add(serde_json::from_value(game("x")).unwrap());
      h.save(&s);
      assert!(h.sessions.is_empty());
    }
  }
}
