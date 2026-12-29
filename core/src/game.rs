// El bucle de la partida: de los mensajes del juego saca quién eres, el modo, los goles y
// quién gana, y apunta la partida en la sesión.
use crate::session::{Match, Outcome, Stats};
use crate::{Core, GameView, Who};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use serde_json::value::RawValue;
use std::collections::VecDeque;

const FEED_MAX: usize = 25;
// Votos con los que sale quien eras la última vez (ver Game::votes).
const LAST_ME_VOTES: u32 = 5;

// "UpdateState" en {"Event":"UpdateState",…}, con o sin espacios.
pub fn event_name(msg: &str) -> Option<&str> {
  let rest = msg.trim_start().strip_prefix('{')?.trim_start().strip_prefix("\"Event\"")?.trim_start().strip_prefix(':')?.trim_start().strip_prefix('"')?;
  rest.split('"').next()
}

// Cuántos jugadores trae un estado, sin leerlo.
pub fn players_in(msg: &str) -> usize {
  msg.matches("PrimaryId").count()
}

#[derive(Deserialize)]
struct Message<'a> {
  #[serde(rename = "Data", borrow)]
  data: Option<&'a RawValue>,
}

// "Data" a veces llega como texto con el JSON dentro.
fn data_of(raw: &str) -> Option<Box<RawValue>> {
  let data = serde_json::from_str::<Message>(raw).ok()?.data?;
  match serde_json::from_str::<String>(data.get()) {
    Ok(text) => RawValue::from_string(text).ok(),
    Err(_) => Some(data.to_owned()),
  }
}

// --- Leer sin fiarse de lo que venga ---
pub fn int(v: &Value) -> i64 {
  v.as_i64().or_else(|| v.as_f64().map(|n| n as i64)).unwrap_or(0)
}
pub fn text(v: &Value) -> &str {
  v.as_str().unwrap_or("")
}
pub fn list(v: &Value) -> &[Value] {
  v.as_array().map_or(&[], Vec::as_slice)
}
// 0 azul, 1 naranja; None, un espectador.
pub fn team_of(player: &Value) -> Option<i64> {
  player["TeamNum"].as_i64().filter(|n| matches!(n, 0 | 1))
}
fn score(teams: &[Value], team: i64) -> i64 {
  teams.iter().find(|t| t["TeamNum"] == team).map_or(0, |t| int(&t["Score"]))
}
fn find<'a>(players: &'a [Value], id: &str) -> Option<&'a Value> {
  players.iter().find(|p| p["PrimaryId"] == id)
}

// Los bots no tienen cuenta ("Unknown|0|0").
pub fn is_bot(id: &str) -> bool {
  let mut parts = id.split('|');
  parts.next().is_none_or(|platform| platform.is_empty() || (platform.eq_ignore_ascii_case("unknown") && id.contains('|'))) || parts.next() == Some("0")
}

// Si un equipo se ha quedado vacío, gana el otro, aunque fuera perdiendo.
fn left_standing(players: &[Value]) -> Option<i64> {
  let has = |team| players.iter().any(|p| team_of(p) == Some(team));
  match (has(0), has(1)) {
    (true, false) => Some(0),
    (false, true) => Some(1),
    _ => None,
  }
}

pub struct State {
  pub data: Value,
  pub raw: Box<RawValue>,
}

impl State {
  pub fn players(&self) -> &[Value] {
    list(&self.data["Players"])
  }
}

// Un estado sin leer todavía.
pub struct Waiting {
  pub raw: String,
  pub at: i64,
  pub players: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FeedItem {
  pub id: String,
  pub icon: &'static str,
  #[serde(rename = "teamNum")]
  pub team: Option<i64>,
  pub mine: bool,
  pub key: &'static str, // en i18n.js
  pub params: FeedNames,
  pub detail: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FeedNames {
  pub name: String,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub other: Option<String>,
}

// Lo que se sabe de la partida que se está jugando.
#[derive(Default)]
struct Current {
  started_at: Option<i64>,
  seen_at: Option<i64>, // si se entra a medias, sin RoundStarted
  round_started: bool,
  decided: bool,
  peak: [i64; 2],
  both_teams: bool,
  ahead: Option<i64>,
  max_players: usize, // el modo sale del máximo: que se vaya alguien no lo cambia
}

pub struct Game {
  pub state: Option<State>,
  pub waiting: Option<Waiting>,
  pub feed: VecDeque<FeedItem>, // lo más nuevo primero
  feed_count: u32,
  // El modo que se juega. Al arrancar, el de la sesión guardada, para seguir con él.
  pub playlist: Option<i64>,
  detected: Option<i64>,
  number: u32,
  in_match: bool, // o en los menús
  key: String,
  current: Current,
  last_result: String, // para no contar dos veces la misma
  first_state_at: Option<i64>,
  last_state_at: i64,
  // --- Quién eres ---
  pub chosen_me: String,
  pub last_me: Who,
  me: Who,
  my_team: Option<i64>,
  // La cámara sigue a uno mismo casi siempre (en una repetición, un momento al rival), así que
  // el más seguido eres tú. Quien eras la última vez sale con unos votos de ventaja.
  votes: Vec<(String, u32)>,
}

impl Game {
  pub fn new(last_me: Who, chosen_me: String, playlist: Option<i64>) -> Self {
    let mut game = Self {
      state: None, waiting: None, feed: VecDeque::new(), feed_count: 0, playlist, detected: None, number: 0, in_match: false, key: String::new(),
      current: Current::default(), last_result: String::new(), first_state_at: None, last_state_at: 0,
      chosen_me, last_me: Who::default(), me: Who::default(), my_team: None, votes: vec![],
    };
    game.remember_me(last_me);
    game
  }

  pub fn remember_me(&mut self, me: Who) {
    if self.last_me.primary_id.is_empty() && !me.primary_id.is_empty() {
      self.votes.push((me.primary_id.clone(), LAST_ME_VOTES));
      self.last_me = me;
    }
  }

  pub fn forget_me(&mut self) {
    self.chosen_me.clear();
    self.last_me = Who::default();
    self.me = Who::default();
    self.votes.clear();
  }

  pub(crate) fn view(&self) -> GameView {
    GameView { number: self.number, live: self.in_match && !self.current.decided, playlist: self.detected }
  }

  // Tú, en esta partida o en la última.
  pub fn who_am_i(&self) -> &Who {
    if self.me.primary_id.is_empty() { &self.last_me } else { &self.me }
  }

  // Lo que se enseña: recién elegido, antes de verlo en una partida.
  pub fn me_view(&self) -> Who {
    let me = self.who_am_i();
    if self.chosen_me.is_empty() || !self.me.primary_id.is_empty() { me.clone() } else { Who { primary_id: self.chosen_me.clone(), name: if me.primary_id == self.chosen_me { me.name.clone() } else { String::new() } } }
  }

  // Los primeros segundos aún no se sabe quién eres.
  pub fn me_is_known(&self) -> bool {
    !self.chosen_me.is_empty() || !self.votes.is_empty() || self.last_state_at - self.first_state_at.unwrap_or(0) > 2000
  }

  // De estos jugadores, tú: el elegido a mano, el más seguido por la cámara o el primero.
  fn find_me<'a>(&self, players: &'a [Value]) -> Option<&'a Value> {
    if !self.chosen_me.is_empty() && let Some(p) = find(players, &self.chosen_me) {
      return Some(p);
    }
    let mut best: Option<(&Value, u32)> = None;
    for (id, votes) in &self.votes {
      if best.is_none_or(|(_, most)| *votes > most) && let Some(p) = find(players, id) {
        best = Some((p, *votes));
      }
    }
    best.map(|(p, _)| p).or(players.first())
  }

  fn my_team_in(&self, players: &[Value]) -> Option<i64> {
    self.find_me(players).and_then(team_of).or(self.my_team)
  }

  fn vote(&mut self, id: &str) {
    match self.votes.iter_mut().find(|(voted, _)| voted == id) {
      Some((_, votes)) => *votes += 1,
      None => self.votes.push((id.to_string(), 1)),
    }
  }

  fn push_feed(&mut self, icon: &'static str, key: &'static str, who: &Value, other: Option<String>, detail: String) {
    self.feed_count += 1;
    let name = text(&who["Name"]).to_string();
    let mine = !name.is_empty() && name == self.me.name;
    self.feed.push_front(FeedItem { id: format!("f{}", self.feed_count), icon, team: who["TeamNum"].as_i64(), mine, key, params: FeedNames { name, other }, detail });
    self.feed.truncate(FEED_MAX);
  }
}

// Lo que se cuenta de los StatfeedEvent. Los goles van aparte, con más detalle, y las
// asistencias, tiros y demás serían demasiado ruido.
fn feed_event(name: &str) -> Option<(&'static str, &'static str)> {
  Some(match name.to_ascii_lowercase().as_str() {
    "demolish" => ("💥", "feed.demolish"),
    "save" => ("🧤", "feed.save"),
    "epicsave" => ("🔥", "feed.epicsave"),
    "savior" => ("🦸", "feed.savior"),
    "playmaker" => ("🎯", "feed.playmaker"),
    "hattrick" => ("🎩", "feed.hattrick"),
    "mvp" => ("🏆", "feed.mvp"),
    _ => return None,
  })
}

impl Core {
  pub(crate) fn choose_me(&mut self, id: String) {
    self.game.chosen_me = id;
    // En la próxima lectura se busca otra vez; mientras tanto se enseña ya.
    self.game.me = Who::default();
    self.changed.me = true;
  }

  pub(crate) fn event(&mut self, raw: &str, at: i64) {
    let Some(event) = event_name(raw) else { return };
    let data: Value = data_of(raw).and_then(|raw| serde_json::from_str(raw.get()).ok()).unwrap_or_default();
    match event {
      "Connected" | "Disconnected" => {
        let connected = event == "Connected";
        self.connected = connected;
        self.changed.connected = true;
        self.note(at, if connected { "✓ Connected to the game" } else { "The game closed the connection" }.into());
        self.game.current = Current::default();
        self.game.in_match = false;
        self.game.key.clear();
        self.overlay.goal(false);
      }
      "MatchCreated" | "MatchInitialized" => {
        self.game.current = Current::default();
        self.game.key = match text(&data["MatchGuid"]) {
          "" => format!("match-{at}"),
          guid => guid.into(),
        };
        self.overlay.goal(false);
        self.game.feed.clear();
        self.changed.feed = true;
        if event == "MatchCreated" || self.game.number == 0 {
          self.game.number += 1;
        }
        self.new_match_lookups();
      }
      // También tras cada gol, al acabar la cuenta atrás.
      "RoundStarted" => {
        self.overlay.goal(false);
        self.game.current.round_started = true;
        self.game.current.started_at.get_or_insert(at);
        self.game.key = self.match_key(&data);
        self.playlist_settled(at);
      }
      "GoalScored" => {
        self.overlay.goal(true);
        let scorer = &data["Scorer"];
        if !text(&scorer["Name"]).is_empty() {
          let assister = Some(text(&data["Assister"]["Name"])).filter(|n| !n.is_empty()).map(String::from);
          let detail = data["GoalSpeed"].as_f64().filter(|v| *v > 0.0).map_or(String::new(), |v| format!("{} km/h", v.round()));
          self.game.push_feed("⚽", if assister.is_some() { "feed.goalAssist" } else { "feed.goal" }, scorer, assister, detail);
          self.changed.feed = true;
        }
      }
      "StatfeedEvent" => {
        let who = &data["MainTarget"];
        if let Some((icon, key)) = feed_event(text(&data["EventName"])) && !text(&who["Name"]).is_empty() {
          let other = Some(text(&data["SecondaryTarget"]["Name"])).filter(|n| !n.is_empty()).unwrap_or("?");
          self.game.push_feed(icon, key, who, Some(other.into()), String::new());
          self.changed.feed = true;
        }
      }
      "MatchEnded" => self.match_ended(&data, at),
      "MatchDestroyed" => self.match_destroyed(&data, at),
      _ => {} // toques de bola, reloj… no se usan
    }
  }

  fn match_key(&self, data: &Value) -> String {
    match (text(&data["MatchGuid"]), self.game.key.as_str()) {
      ("", "") => "no-guid".into(),
      ("", key) => key.into(),
      (guid, _) => guid.into(),
    }
  }

  // Lee el último UpdateState que haya llegado.
  pub(crate) fn read_state(&mut self) {
    let Some(Waiting { raw, at, .. }) = self.game.waiting.take() else { return };
    let Some(raw) = data_of(&raw) else { return };
    let Ok(data) = serde_json::from_str::<Value>(raw.get()) else { return };
    if !data.is_object() {
      return;
    }
    self.touch(at);
    let state = State { data, raw };
    self.find_me_in(&state);

    let game = &mut self.game;
    game.in_match = true;
    game.first_state_at.get_or_insert(at);
    game.last_state_at = at;
    let (players, info) = (state.players(), &state.data["Game"]);
    let teams = list(&info["Teams"]);
    let now = &mut game.current;
    now.seen_at.get_or_insert(at);
    now.both_teams |= [0, 1].iter().all(|&team| players.iter().any(|p| team_of(p) == Some(team)));
    let (blue, orange) = (score(teams, 0), score(teams, 1));
    now.peak = [now.peak[0].max(blue), now.peak[1].max(orange)];
    let winner = text(&info["Winner"]).to_lowercase();
    if blue != orange {
      now.ahead = Some((orange > blue) as i64);
    } else if info["bHasWinner"] == true && !winner.is_empty() && let Some(team) = teams.iter().find(|t| text(&t["Name"]).to_lowercase() == winner) {
      now.ahead = team["TeamNum"].as_i64().or(now.ahead);
    }
    if let Some(guid) = [&state.data["MatchGuid"], &info["MatchGuid"]].into_iter().map(text).find(|g| !g.is_empty()) {
      game.key = guid.into();
    }
    now.max_players = now.max_players.max(players.len());
    let playlist = match now.max_players {
      2 => Some(10),
      4 => Some(11),
      6 => Some(13),
      _ => None,
    };
    if playlist.is_some() {
      game.detected = playlist;
      game.playlist = playlist;
    }
    self.game.state = Some(state);
    self.changed.state = true;
  }

  fn find_me_in(&mut self, state: &State) {
    let players = state.players();
    let info = &state.data["Game"];
    let target = if info["bHasTarget"] == true { text(&info["Target"]["Name"]) } else { "" };
    if !target.is_empty() && let Some(p) = players.iter().find(|p| p["Name"] == target) {
      let id = text(&p["PrimaryId"]);
      if !is_bot(id) {
        self.game.vote(id);
      }
    }
    let Some(player) = self.game.find_me(players) else { return };
    let (id, name) = (text(&player["PrimaryId"]), text(&player["Name"]));
    if id.is_empty() {
      return;
    }
    self.game.my_team = team_of(player).or(self.game.my_team);
    let changed = self.game.me.primary_id != id;
    if !changed && (name.is_empty() || self.game.me.name == name) {
      return;
    }
    self.game.me = Who { primary_id: id.into(), name: name.into() };
    self.changed.me = true;
    if changed {
      self.lookups.new_me(id);
    }
    if !is_bot(id) && self.game.last_me != self.game.me {
      self.game.last_me = self.game.me.clone();
      self.save_session = true;
    }
  }

  fn match_ended(&mut self, data: &Value, at: i64) {
    self.overlay.goal(false);
    let state = self.game.state.take();
    let last = state.as_ref().map_or(&Value::Null, |s| &s.data);
    let pick = |own: &'_ Value, old: &'_ Value| if own.is_array() { own.clone() } else { old.clone() };
    let teams = pick(&data["Teams"], &last["Game"]["Teams"]);
    let players = pick(&data["Players"], &last["Players"]);
    self.game.state = state;
    let (teams, players) = (list(&teams), list(&players));
    let now = &self.game.current;
    let score = [score(teams, 0).max(now.peak[0]), score(teams, 1).max(now.peak[1])];
    // Gana el que se quede si el otro equipo se va; si no, el de más goles (nunca hay empates).
    // El WinnerTeamNum del juego solo desempata un marcador que se nos haya quedado corto.
    let winner = left_standing(players)
      .filter(|_| now.both_teams)
      .or((score[0] != score[1]).then_some((score[1] > score[0]) as i64))
      .or(data["WinnerTeamNum"].as_i64().filter(|n| matches!(n, 0 | 1)));
    if winner.is_some() {
      let result = self.game.my_team_in(players).map(|team| if winner == Some(team) { Outcome::W } else { Outcome::L });
      self.record(self.match_key(data), winner, result, score, players, at);
    }
  }

  fn match_destroyed(&mut self, data: &Value, at: i64) {
    self.overlay.goal(false);
    self.game.in_match = false;
    let now = &self.game.current;
    let started = now.round_started || now.peak != [0, 0];
    if !now.decided && started && now.both_teams {
      let players = self.game.state.as_ref().map(|s| s.players().to_vec()).unwrap_or_default();
      if let Some(team) = self.game.my_team_in(&players) {
        // Te has ido antes del final: gana quien fuera por delante, y el empate es derrota.
        let winner = left_standing(&players).or(now.ahead);
        let result = if winner == Some(team) { Outcome::W } else { Outcome::L };
        self.record(self.match_key(data), winner, Some(result), now.peak, &players, at);
      }
    }
    self.game.current = Current::default();
    self.game.key.clear();
  }

  fn record(&mut self, key: String, winner: Option<i64>, result: Option<Outcome>, [blue, orange]: [i64; 2], players: &[Value], at: i64) {
    let signature = format!("{key}|{winner:?}|{blue}|{orange}");
    if signature == self.game.last_result {
      return;
    }
    self.game.last_result = signature;
    self.game.current.decided = true;
    let id = format!("{at}-{blue}-{orange}");
    if self.history.is_saved(&id) {
      return;
    }
    self.playlist_settled(at);
    let me = self.game.find_me(players).unwrap_or(&Value::Null);
    // El MVP es el de más puntos del equipo que gana.
    let mut top = &Value::Null;
    for p in players.iter().filter(|p| winner.is_some() && team_of(p) == winner) {
      if int(&p["Score"]) > int(&top["Score"]) {
        top = p;
      }
    }
    let mvp = !text(&top["PrimaryId"]).is_empty() && top["PrimaryId"] == me["PrimaryId"];
    let stat = |name: &str| int(&me[name]);
    let stats = Stats { goals: stat("Goals"), assists: stat("Assists"), saves: stat("Saves"), shots: stat("Shots"), score: stat("Score"), demos: stat("Demos"), mvps: mvp as i64 };
    let now = &self.game.current;
    self.session.add(Match {
      id,
      started_at: now.started_at.or(now.seen_at).unwrap_or(at),
      ended_at: at,
      blue_score: blue,
      orange_score: orange,
      result,
      playlist_id: self.game.playlist,
      stats,
      mmr_delta: None,
      mmr: None,
    });
    self.session_changed();
    self.note(at, format!("Match {blue}-{orange} → {}", result.map_or("?".into(), |r| format!("{r:?}"))));
  }
}
