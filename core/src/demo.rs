// Modo demo: una partida inventada, con los mismos mensajes que manda el juego, y jugadores y
// rangos de mentira. Lo demás (historial, MMR, marcador…) es el código de verdad.
use crate::session::{MIN, Match, Outcome, Stats, Track};
use crate::history::Record;
use crate::{Action, Core, Found, History, Patch, Saved, event_name};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};

const ME: &str = "RocketFan";
const NAMES: [&str; 10] = ["Nova", "Kairo", "Zephyr", "Mako", "Vex", "Orbit", "Pixel", "Rune", "Axiom", "Blitz"];
const TIERS: [&str; 7] = ["Bronze", "Silver", "Gold", "Platinum", "Diamond", "Champion", "Grand Champion"];
const DIVISIONS: [&str; 4] = ["I", "II", "III", "IV"];
const DAY: i64 = 24 * 60 * MIN;
const TICK: i64 = 250;
const POLL: i64 = 5000; // aquí el MMR tarda segundos en cambiar, no un minuto
const MMR_DELAY: i64 = 4000;

#[derive(Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
pub enum Play {
  // today: la medianoche de hoy en este PC. web: se maneja desde la web, donde el MMR
  // cambia siempre y pasar a otro modo no es abandonar.
  #[serde(rename_all = "camelCase")]
  Start { today: i64, size: usize, web: bool },
  Tick,
  Match { size: usize },
  Goal { team: usize },
  Stat { name: String },
  End,
  Leave,
  Profile { name: Option<String> },
}

#[derive(Deserialize)]
#[serde(untagged)]
pub enum Request {
  Play(Play),
  App(Action),
}

#[derive(Serialize)]
pub struct Answer {
  patch: Patch,
  reply: Value,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "PascalCase")]
struct Player {
  name: &'static str,
  primary_id: String,
  team_num: usize,
  score: i64,
  goals: i64,
  assists: i64,
  saves: i64,
  shots: i64,
  touches: i64,
  demos: i64,
  // Solo la de tu equipo, como en el juego.
  #[serde(skip_serializing_if = "Option::is_none")]
  boost: Option<i64>,
}

struct Playing {
  guid: String,
  score: [i64; 2],
  seconds: i64,
  players: Vec<Player>,
}

// Un generador sencillo; con la misma semilla salen siempre los mismos números.
struct Random(i64);
impl Random {
  fn next(&mut self) -> f64 {
    self.0 = self.0 * 16807 % 2_147_483_647;
    self.0 as f64 / 2_147_483_647.0
  }
  fn below(&mut self, n: usize) -> usize {
    (self.next() * n as f64) as usize
  }
}

pub struct Demo {
  core: Core,
  random: Random,
  game: Option<Playing>,
  ticks: u32,
  web: bool,
  ratings: BTreeMap<i64, i64>,         // los tuyos
  coming: Option<(i64, i64, i64)>,     // (cuándo, modo, cambio) del MMR
}

impl Demo {
  pub fn start(today: i64, size: usize, web: bool, now: i64) -> Self {
    let history = History { sessions: past_sessions(today), ready: true, error: String::new() };
    let mut core = Core::new(Saved::default(), history, now);
    core.lookups.spacing = 0;
    core.lookups.poll = POLL;
    let mut demo = Self { core, random: Random(now.rem_euclid(2_147_483_646) + 1), game: None, ticks: 0, web, ratings: BTreeMap::from([(10, 640), (11, 1015), (13, 880)]), coming: None };
    demo.core.set_connected(true, now);
    demo.new_match(size, now);
    demo
  }

  // Recibe lo que piden los botones (o la app) y contesta con lo que ha cambiado.
  pub fn call(demo: &mut Option<Demo>, request: Request, now: i64) -> Result<Answer, String> {
    if let Request::Play(Play::Start { today, size, web }) = request {
      *demo = Some(Self::start(today, size, web, now));
    }
    let demo = demo.as_mut().ok_or("not started")?;
    let reply = match request {
      Request::App(action) => demo.core.act(action, now)?,
      Request::Play(play) => demo.play(play, now),
    };
    demo.answer_lookups(now);
    let _ = demo.core.take_files(); // nada de la demo se guarda
    Ok(Answer { patch: demo.core.take(false), reply })
  }

  fn play(&mut self, play: Play, now: i64) -> Value {
    match play {
      Play::Start { .. } => {}
      Play::Tick => self.tick(now),
      Play::Match { size } => self.new_match(size, now),
      Play::Goal { team } => self.goal(team.min(1), now),
      Play::Stat { name } => self.stat(&name, now),
      Play::End => self.end(now),
      Play::Leave => self.leave(now),
      Play::Profile { name } => return self.full_profile(name.as_deref().unwrap_or(ME)),
    }
    Value::Null
  }

  fn send(&mut self, event: &str, mut data: Value, now: i64) {
    if let Some(game) = &self.game {
      data["MatchGuid"] = json!(game.guid);
    }
    let raw = format!(r#"{{"Event":"{event}","Data":{data}}}"#);
    debug_assert_eq!(event_name(&raw), Some(event));
    self.core.message(raw, now);
  }

  // Se llama cada 250 ms.
  fn tick(&mut self, now: i64) {
    if let Some((at, mode, change)) = self.coming && now >= at {
      *self.ratings.entry(mode).or_default() += change;
      self.coming = None;
    }
    let Some(game) = &mut self.game else { return };
    self.ticks += 1;
    if self.ticks.is_multiple_of((1000 / TICK) as u32) && game.seconds > 0 {
      game.seconds -= 1;
    }
    for p in game.players.iter_mut().filter(|p| p.team_num == 0) {
      p.boost = Some((50.0 + 50.0 * (now as f64 / 700.0 + p.name.len() as f64).sin()).round() as i64);
    }
    let info = json!({
      "Teams": [{ "Name": "Blue", "TeamNum": 0, "Score": game.score[0] }, { "Name": "Orange", "TeamNum": 1, "Score": game.score[1] }],
      "TimeSeconds": game.seconds, "bOvertime": false, "Arena": "Cosmic_Night_P", "bHasTarget": true, "Target": { "Name": ME }, "bHasWinner": false,
    });
    let state = json!({ "Players": game.players, "Game": info });
    self.send("UpdateState", state, now);
  }

  fn new_match(&mut self, size: usize, now: i64) {
    if !self.web {
      self.leave(now);
    }
    let size = if matches!(size, 2 | 6) { size } else { 4 };
    let mut names = NAMES;
    for i in (1..names.len()).rev() {
      names.swap(i, self.random.below(i + 1));
    }
    let player = |(i, name): (usize, &'static str)| Player {
      name, primary_id: format!("Epic|{name}|0"), team_num: (i >= size / 2) as usize, score: 0, goals: 0, assists: 0, saves: 0, shots: 0, touches: 0, demos: 0, boost: None,
    };
    let players = [ME].into_iter().chain(names).take(size).enumerate().map(player).collect();
    self.game = Some(Playing { guid: format!("demo-{now}"), score: [0, 0], seconds: 300, players });
    for event in ["MatchCreated", "MatchInitialized", "RoundStarted"] {
      self.send(event, json!({}), now);
    }
    self.tick(now);
  }

  fn goal(&mut self, team: usize, now: i64) {
    let Some(game) = &mut self.game else { return };
    let mates: Vec<usize> = (0..game.players.len()).filter(|&i| game.players[i].team_num == team).collect();
    let scorer = mates[self.random.below(mates.len())];
    let assister = mates.into_iter().find(|&i| i != scorer && self.random.next() < 0.6);
    game.score[team] += 1;
    let p = &mut game.players[scorer];
    p.goals += 1;
    p.shots += 1;
    p.score += 100;
    if let Some(i) = assister {
      game.players[i].assists += 1;
      game.players[i].score += 50;
    }
    let who = |i: Option<usize>| json!({ "Name": i.map_or("", |i| game.players[i].name), "TeamNum": team });
    let goal = json!({ "GoalSpeed": 60.0 + self.random.next() * 90.0, "Scorer": who(Some(scorer)), "Assister": who(assister) });
    self.send("GoalScored", goal, now);
  }

  fn stat(&mut self, name: &str, now: i64) {
    let Some(game) = &mut self.game else { return };
    let i = self.random.below(game.players.len());
    let team = game.players[i].team_num;
    let mut victim = "";
    if name == "Demolish" {
      let rivals: Vec<_> = game.players.iter().filter(|p| p.team_num != team).collect();
      victim = rivals[self.random.below(rivals.len())].name;
      game.players[i].demos += 1;
      game.players[i].score += 20;
    } else {
      game.players[i].saves += 1;
      game.players[i].score += 50;
    }
    let event = json!({ "EventName": name, "MainTarget": { "Name": game.players[i].name, "TeamNum": team }, "SecondaryTarget": { "Name": victim, "TeamNum": 1 - team } });
    self.send("StatfeedEvent", event, now);
  }

  // Como en el juego, el MMR cambia después, y la app tiene que ir a mirarlo.
  fn end(&mut self, now: i64) {
    let Some(game) = &self.game else { return };
    if game.score[0] == game.score[1] {
      self.goal(0, now); // nunca hay empates
    }
    self.tick(now);
    let Some(game) = &self.game else { return };
    let winner = (game.score[1] > game.score[0]) as i64;
    let mode = match game.players.len() {
      2 => 10,
      4 => 11,
      _ => 13,
    };
    // De vez en cuando es una casual, que no lo cambia.
    let ranked = self.web || self.random.next() >= 0.15;
    let change = (8 + self.random.below(6) as i64) * if winner == 0 { 1 } else { -1 };
    self.coming = ranked.then_some((now + MMR_DELAY, mode, change));
    self.send("MatchEnded", json!({ "WinnerTeamNum": winner }), now);
    self.leave(now);
  }

  fn leave(&mut self, now: i64) {
    if self.game.is_some() {
      self.send("MatchDestroyed", json!({}), now);
      self.game = None;
    }
  }

  // --- Rangos inventados: cada nombre tiene siempre los mismos ---
  fn answer_lookups(&mut self, now: i64) {
    while let Some(lookup) = self.core.next_lookup(now, true) {
      let profile = self.profile(&lookup.name);
      self.core.looked_up(&lookup, Ok(Found { profile, cached: true }), now);
    }
  }

  fn rank(&self, name: &str, mode: i64) -> Rank {
    let mine = self.ratings.get(&mode).filter(|_| name == ME).copied();
    let mmr = mine.unwrap_or_else(|| 300 + (hash(&format!("{name}{mode}")) % 1400) as i64);
    let (tier, step) = ((mmr / 230).clamp(0, 6), mmr / 77 % 3);
    Rank { mmr, tier: tier * 3 + step + 1, name: format!("{} {}", TIERS[tier as usize], DIVISIONS[step as usize]), division: DIVISIONS[(hash(name) % 4) as usize] }
  }

  fn profile(&self, name: &str) -> Value {
    let mut segments: Vec<Value> = [10, 11, 13].map(|mode| {
      let r = self.rank(name, mode);
      json!({ "type": "playlist", "attributes": { "playlistId": mode }, "stats": {
        "tier": { "value": r.tier, "metadata": { "name": r.name } }, "division": { "metadata": { "name": format!("Division {}", r.division) } }, "rating": { "value": r.mmr },
      } })
    }).into();
    let h = hash(name);
    let stat = |n: u32| json!({ "displayValue": n.to_string() });
    segments.push(json!({ "type": "overview", "stats": { "wins": stat(200 + h % 3000), "goals": stat(500 + h % 9000), "goalShotRatio": stat(20 + h % 20) } }));
    json!({ "platformInfo": { "platformUserHandle": name }, "segments": segments })
  }

  // El de la pestaña Perfil.
  fn full_profile(&self, name: &str) -> Value {
    // Los tres de siempre, igual que en su tarjeta.
    let mut modes: Vec<Value> = [(10, 38, 3), (11, 126, -2), (13, 54, 1)].map(|(mode, matches, streak)| {
      let r = self.rank(name, mode);
      json!({ "playlist": mode, "tier": r.tier, "rank": r.name, "division": r.division, "mmr": r.mmr, "matches": matches, "streak": streak })
    }).into();
    modes.extend([(61, 12, "IV", 9, 1), (27, 10, "I", 0, -1), (28, 11, "II", 12, 4), (29, 9, "III", 0, 1), (30, 12, "I", 3, -3), (63, 0, "", 2, 1), (0, 0, "", 0, 1)].map(|(mode, tier, division, matches, streak): (i64, usize, _, _, _)| {
      let ranked = tier > 0;
      let rank = ranked.then(|| format!("{} {}", TIERS[(tier - 1) / 3], DIVISIONS[(tier - 1) % 3]));
      json!({ "playlist": mode, "tier": tier, "division": ranked.then_some(division), "matches": matches, "streak": streak, "rank": rank, "mmr": if ranked { 130 + tier * 55 } else { 600 } })
    }));
    json!({
      "playerId": format!("demo|{name}"), "name": name, "club": { "name": "Demo Club", "tag": "DEMO" },
      "stats": { "Wins": 1284, "Goals": 3127, "Assists": 1206, "Saves": 2894, "Shots": 7010, "MVPs": 455 },
      "reward": { "level": 3, "wins": 6 }, "modes": modes,
    })
  }
}

struct Rank {
  mmr: i64,
  tier: i64,
  name: String,
  division: &'static str,
}

fn hash(s: &str) -> u32 {
  s.bytes().fold(7, |h: u32, b| h.wrapping_mul(31).wrapping_add(b as u32))
}

// Unas 40 sesiones de las últimas 11 semanas, siempre las mismas.
fn past_sessions(today: i64) -> Vec<Record> {
  let mut random = Random(11);
  let mut ratings = HashMap::from([(10, 610), (11, 940), (13, 850)]);
  let mut sessions = vec![];
  let mut days_ago = 78;
  while days_ago > 0 {
    let mut time = (today - days_ago * DAY) as f64 + (17.0 + random.next() * 5.0) * 3_600_000.0;
    let id = time.round() as i64;
    let form = random.next() * 0.36 + 0.35; // lo fácil que es ganar hoy
    let mut mmr = BTreeMap::new();
    let mut matches = vec![];
    for _ in 0..3 + random.below(9) {
      let mode = [11, 11, 11, 13, 10][random.below(5)];
      let won = random.next() < form;
      let delta = (7 + random.below(5) as i64) * if won { 1 } else { -1 };
      let loser = random.below(4) as i64;
      let winner = loser + 1 + random.below(3) as i64;
      let started_at = time.round() as i64;
      let ended_at = (time + (5.0 + random.next() * 3.0) * MIN as f64).round() as i64;
      let rating = ratings.entry(mode).or_default();
      let track = mmr.entry(mode).or_insert(Track { start: *rating, current: 0 });
      *rating += delta;
      track.current = *rating;
      let mut upto = |n| random.below(n) as i64;
      let mut stats = Stats { goals: upto(3), assists: upto(2), saves: upto(3), shots: 2 + upto(3), score: 300, demos: upto(2), mvps: 0 };
      stats.mvps = (won && random.next() < 0.5) as i64;
      let (blue_score, orange_score) = if won { (winner, loser) } else { (loser, winner) };
      let result = Some(if won { Outcome::W } else { Outcome::L });
      matches.push(Match { id: ended_at.to_string(), started_at, ended_at, blue_score, orange_score, result, playlist_id: Some(mode), stats, mmr_delta: Some(delta), mmr: Some(*rating) });
      time = ended_at as f64 + (1.0 + random.next() * 4.0) * MIN as f64;
    }
    sessions.push(Record { id, started_at: id, ended_at: matches.last().map_or(id, |m| m.ended_at), mmr, matches });
    days_ago -= 1 + random.below(3) as i64;
  }
  sessions
}
