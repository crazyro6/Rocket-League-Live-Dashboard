use super::*;
use crate::demo::{Demo, Request};
use crate::session::{MIN, Outcome};

const T: i64 = 1_800_000_000_000;
const SEC: i64 = 1000;

// Una partida contada a la app: `mia` y `ana` de azul, `leo` y `eva` de naranja.
struct Game {
  core: Core,
  now: i64,
  mmr: i64,
}

fn player(name: &str) -> Value {
  let team = matches!(name, "leo" | "eva") as i64;
  json!({ "Name": name, "PrimaryId": format!("Epic|{name}|0"), "TeamNum": team, "Score": 100, "Goals": 1 })
}

fn profile(mmr: i64) -> Value {
  json!({ "segments": [{ "type": "playlist", "attributes": { "playlistId": 11 }, "stats": { "rating": { "value": mmr } } }] })
}

const FOUR: [&str; 4] = ["ana", "mia", "leo", "eva"];

impl Game {
  fn new() -> Self {
    let mut game = Self { core: Core::new(Saved::default(), History::load(Ok(None)), T), now: T, mmr: 1000 };
    game.core.set_connected(true, T);
    game
  }
  fn event(&mut self, name: &str, data: Value) -> &mut Self {
    self.now += SEC;
    self.core.message(format!(r#"{{"Event":"{name}","Data":{data}}}"#), self.now);
    self
  }
  fn state(&mut self, names: &[&str], blue: i64, orange: i64) -> &mut Self {
    let players: Vec<_> = names.iter().map(|n| player(n)).collect();
    let teams = json!([{ "Name": "Blue", "TeamNum": 0, "Score": blue }, { "Name": "Orange", "TeamNum": 1, "Score": orange }]);
    self.event("UpdateState", json!({ "Players": players, "Game": { "Teams": teams, "bHasTarget": true, "Target": { "Name": "mia" } } }))
  }
  fn start(&mut self) -> &mut Self {
    self.event("MatchCreated", json!({})).event("RoundStarted", json!({})).state(&FOUR, 0, 0)
  }
  // Deja pasar el tiempo, contestando a lo que se pregunte. -> a quién se ha preguntado.
  fn wait(&mut self, ms: i64, everyone: bool) -> Vec<String> {
    let mut asked = vec![];
    for _ in 0..ms / SEC {
      self.now += SEC;
      while let Some(lookup) = self.core.next_lookup(self.now, everyone) {
        assert_eq!(lookup.fresh, lookup.identifier == "mia");
        let mmr = if lookup.fresh { self.mmr } else { 700 };
        self.core.looked_up(&lookup, Ok(Found { profile: profile(mmr), cached: false }), self.now);
        asked.push(lookup.identifier);
      }
    }
    asked
  }
  // (resultado, azul, naranja, cambio de MMR), la más nueva primero.
  fn played(&mut self) -> Vec<(Option<Outcome>, i64, i64, Option<i64>)> {
    self.core.read_state();
    self.core.session.history.iter().map(|m| (m.result, m.blue_score, m.orange_score, m.mmr_delta)).collect()
  }
}

const W: Option<Outcome> = Some(Outcome::W);
const L: Option<Outcome> = Some(Outcome::L);

#[test]
fn a_whole_match_and_its_mmr() {
  let mut g = Game::new();
  g.start();
  assert_eq!(g.wait(20 * SEC, true), ["mia", "ana", "leo", "eva"]); // tú el primero, y de uno en uno
  g.event("GoalScored", json!({ "GoalSpeed": 91.6, "Scorer": { "Name": "mia", "TeamNum": 0 }, "Assister": { "Name": "" } }));
  let patch = g.core.take(false);
  assert_eq!((patch.goal, patch.game), (Some(true), Some(GameView { number: 1, live: true, playlist: Some(11) })));
  assert_eq!(serde_json::to_value(&patch.feed.unwrap()[0]).unwrap(), json!({ "id": "f1", "icon": "⚽", "teamNum": 0, "mine": true, "key": "feed.goal", "params": { "name": "mia" }, "detail": "92 km/h" }));
  g.event("RoundStarted", json!({})).state(&FOUR, 1, 0).event("MatchEnded", json!({ "WinnerTeamNum": 0 }));
  assert!(!g.core.take(false).game.unwrap().live);
  g.event("MatchDestroyed", json!({}));
  assert_eq!(g.played(), [(W, 1, 0, None)]);
  let m = &g.core.session.history[0];
  assert_eq!((m.playlist_id, m.stats.goals, m.stats.mvps, m.ended_at - m.started_at), (Some(11), 1, 0, 25 * SEC)); // el MVP es ana: el primero con más puntos

  // El MMR tarda: se pregunta cada 45 s hasta que cambia, y ya no más.
  assert_eq!(g.wait(60 * SEC, true), ["mia"]);
  g.mmr = 1009;
  assert_eq!(g.wait(20 * MIN, true), ["mia"]);
  assert_eq!(g.played(), [(W, 1, 0, Some(9))]);
  // Si no cambia (una casual), se deja a los 6 minutos.
  g.start().event("MatchEnded", json!({ "WinnerTeamNum": 1 }));
  let asked = g.wait(20 * MIN, true);
  assert!((10..=12).contains(&asked.len()), "{asked:?}");
  assert_eq!(g.played()[0], (L, 0, 0, None));
}

#[test]
fn who_wins_when_somebody_leaves() {
  // El rival se va ganando: el marcador dice derrota, pero ganas tú.
  let mut g = Game::new();
  g.start().state(&FOUR, 0, 2).state(&["ana", "mia"], 0, 2).event("MatchEnded", json!({ "WinnerTeamNum": 1 }));
  assert_eq!(g.played(), [(W, 0, 2, None)]);
  assert_eq!(g.core.session.history[0].playlist_id, Some(11)); // sigue siendo un 2v2
  g.event("MatchDestroyed", json!({}));
  assert_eq!(g.played().len(), 1);
  // Te vas tú: gana quien fuera por delante, y con empate pierdes.
  for (blue, orange, result) in [(2, 1, W), (1, 2, L), (0, 0, L)] {
    g.start().state(&FOUR, blue, orange).event("MatchDestroyed", json!({}));
    assert_eq!(g.played()[0], (result, blue, orange, None));
  }
  // Una partida que ni empezó, o sin rivales (entrenamiento), no cuenta.
  g.event("MatchCreated", json!({})).state(&FOUR, 0, 0).event("MatchDestroyed", json!({}));
  g.event("MatchCreated", json!({})).event("RoundStarted", json!({})).state(&["mia"], 3, 0).event("MatchDestroyed", json!({}));
  assert_eq!(g.played().len(), 4);
}

#[test]
fn the_camera_or_you_say_who_you_are() {
  let mut g = Game::new();
  g.start();
  assert_eq!(g.core.take(false).me.unwrap().name, "mia");
  let me = |id: &str| Action::Prefs { me: id.into(), idle_hours: 2.0 };
  g.core.act(me("Epic|eva|0"), g.now).unwrap();
  assert_eq!(g.core.take(false).me.unwrap().primary_id, "Epic|eva|0"); // al momento
  g.state(&FOUR, 1, 0).event("MatchEnded", json!({}));
  assert_eq!(g.played(), [(L, 1, 0, None)]);
  // Con otra gente, la elección no vale y manda la cámara.
  g.start().state(&["leo", "mia"], 1, 0).event("MatchDestroyed", json!({}));
  assert_eq!(g.played()[0], (W, 1, 0, None));
  // Se guarda para la próxima vez, y «olvidar» lo borra.
  let saved: Saved = serde_json::from_str(&g.core.take_files().0.unwrap()).unwrap();
  assert_eq!((saved.chosen_me.as_str(), saved.me.name.as_str(), saved.session.history.len()), ("Epic|eva|0", "mia", 2));
  assert_eq!(Core::new(saved, History::load(Ok(None)), g.now).take(true).me.unwrap().primary_id, "Epic|eva|0");
  g.core.act(Action::ForgetMe, g.now).unwrap();
  assert_eq!(g.core.take(true).me, Some(Who::default()));
}

#[test]
fn in_the_tray_only_your_ranks_are_asked_for() {
  let mut g = Game::new();
  g.start();
  assert_eq!(g.wait(MIN, false), ["mia"]);
  assert_eq!(g.wait(MIN, true), ["ana", "leo", "eva"]); // se abre la ventana
}

#[test]
fn a_failed_lookup_waits_and_never_hides_a_profile() {
  let mut g = Game::new();
  g.start();
  let fail = |status, retry_after| Err(NotFound { status, message: "bad token".into(), retry_after });
  let ask = |g: &mut Game, result| {
    let lookup = g.core.next_lookup(g.now, true).unwrap();
    g.core.looked_up(&lookup, result, g.now);
    lookup.identifier
  };
  assert_eq!(ask(&mut g, fail(429, Some(60))), "mia");
  assert_eq!(g.core.lookups.source.limited_until, g.now + 60 * SEC);
  assert!(g.core.next_lookup(g.now + 61 * SEC, true).is_none());
  g.now += 62 * SEC;
  assert_eq!(ask(&mut g, fail(401, None)), "mia");
  assert_eq!(g.core.lookups.source.prime_error, "bad token");
  g.now += 5 * SEC;
  assert_eq!(ask(&mut g, fail(404, None)), "ana"); // el que falla espera; los demás siguen
  assert_eq!(g.core.lookups.profiles["Epic|ana|0"], None);
  assert_eq!(g.wait(MIN, true).len(), 3);
  assert!(g.core.lookups.source == lookups::Source::default());
  g.start();
  g.now += SEC;
  assert_eq!(ask(&mut g, fail(404, None)), "mia");
  assert!(g.core.lookups.profiles["Epic|mia|0"].is_some());
}

#[test]
fn the_mode_is_seen_after_reading_the_mmr() {
  let mut g = Game::new();
  g.event("MatchCreated", json!({})).state(&["mia", "leo"], 0, 0);
  g.wait(SEC, true); // aún no han entrado todos: parece un 1v1
  g.state(&FOUR, 0, 0).event("RoundStarted", json!({}));
  assert_eq!((g.core.session.mmr_active_playlist, g.core.session.mmr_session[&11].start), (Some(11), 1000));
}

#[test]
fn a_quiet_state_waits_and_a_broken_message_is_ignored() {
  let mut g = Game::new();
  g.start();
  g.core.take(false);
  assert!(g.core.take(false).is_empty());
  for bad in ["{", r#"{"Event":"UpdateState","Data":7}"#, r#"{"Event":"UpdateState"}"#, r#"{"Event":"GoalScored","Data":"no"}"#, r#"{"Event":"MatchEnded","Data":{"Players":[null],"Teams":[1]}}"#, "hola"] {
    g.core.message(bad.into(), g.now);
    g.core.take(false);
  }
  // Datos como texto con el JSON dentro, y espacios de más.
  let inner = json!({ "Players": FOUR.map(player), "Game": { "Teams": [{ "TeamNum": 1, "Score": 4.0 }] } }).to_string();
  g.core.message(format!(" {{ \"Event\" : \"UpdateState\", \"Data\": {} }}", json!(inner)), g.now);
  assert_eq!(g.core.take(false).state.unwrap().get(), inner);
}

#[test]
fn what_an_older_version_left_is_adopted_once() {
  let old = r#"{"startedAt":5,"history":[{"id":"a","startedAt":5,"endedAt":9,"blueScore":1,"orangeScore":0,"result":"W","playlistId":11,"stats":{"goals":1},"mmrDelta":null}],"mmrSession":{"11":{"start":900,"current":900}},"mmrActivePlaylist":11,"sessionStats":{"goals":1},"mmrSeries":{"11":[900]},"mmrSeen":{"10":600,"11":900}}"#;
  let old: Session = serde_json::from_str(old).unwrap();
  let me = Who { primary_id: "Epic|mia|0".into(), name: "mia".into() };
  let mut core = Core::new(Saved::default(), History::load(Ok(None)), 10);
  core.adopt(old.clone(), me.clone(), 10);
  assert_eq!((core.session.clone(), core.game.last_me.clone(), core.game.playlist), (old.clone(), me.clone(), Some(11)));
  // Con partidas nuevas ya apuntadas, se quedan esas.
  let mut g = Game::new();
  g.start().event("MatchEnded", json!({ "WinnerTeamNum": 0 }));
  g.core.adopt(old, me, g.now);
  assert_eq!(g.played(), [(W, 0, 0, None)]);
}

#[test]
fn a_new_session_starts_after_a_long_break() {
  let mut g = Game::new();
  g.start().event("MatchEnded", json!({ "WinnerTeamNum": 0 }));
  g.now += 3 * HOUR;
  g.start();
  assert!(g.played().is_empty());
  g.event("MatchEnded", json!({ "WinnerTeamNum": 0 }));
  g.core.take(false);
  assert_eq!(g.core.history.sessions.len(), 2);
  let id = g.core.history.sessions[0].id;
  g.core.act(Action::Delete { id }, g.now).unwrap();
  assert_eq!(serde_json::from_str::<Value>(&g.core.take_files().1.unwrap()).unwrap()["sessions"].as_array().unwrap().len(), 1);
}

#[test]
fn the_demo_plays_by_itself() {
  let mut demo = None;
  let mut now = T;
  let mut ask = |json: &str, ms: i64| {
    now += ms;
    let request: Request = serde_json::from_str(json).unwrap();
    serde_json::to_value(Demo::call(&mut demo, request, now).ok().unwrap()).unwrap()
  };
  let first = ask(r#"{"do":"start","today":1799971200000,"size":6,"web":true}"#, 0);
  assert_eq!((first["patch"]["game"]["playlist"].as_i64(), first["patch"]["profiles"].as_object().unwrap().len()), (Some(13), 6));
  ask(r#"{"do":"goal","team":0}"#, 250);
  let end = ask(r#"{"do":"end"}"#, 250);
  assert_eq!(end["patch"]["session"]["history"][0]["result"], "W");
  let mut delta = Value::Null;
  for _ in 0..40 {
    let patch = &ask(r#"{"do":"tick"}"#, 250)["patch"];
    if patch["session"].is_object() {
      delta = patch["session"]["history"][0]["mmrDelta"].clone();
    }
  }
  assert!(delta.as_i64().unwrap() >= 8);
  assert_eq!(ask(r#"{"do":"profile"}"#, 0)["reply"]["name"], "RocketFan");
  assert!(ask(r#"{"do":"export","favorites":[]}"#, 0)["reply"].as_str().unwrap().contains("rl-match-pulse"));
}
