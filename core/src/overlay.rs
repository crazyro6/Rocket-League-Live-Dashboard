// El overlay: cuándo sale y qué enseña cada elemento. Dónde va cada cosa dentro del elemento lo
// dice layout.rs; pintarlo y ponerlo encima del juego es de la app (src-tauri/src/overlay.rs).
use crate::Core;
use crate::game::{FeedItem, FeedNames, int, is_bot, list, team_of, text};
use crate::session::{Outcome, Session, Track};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap, VecDeque};

const FEED_ROWS: usize = 4;

// --- Lo que se elige en los ajustes (src/overlayModel.js) ---
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum When {
  Always,
  Goal,
  Key,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Who {
  #[default]
  All,
  Me,
  Team,
  Rivals,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
  Players,
  Session,
  Score,
  Feed,
}

// x, y: 0 lo pega a la izquierda o arriba y 1 a la derecha o abajo. size: 1 = 100 %.
// bg: opacidad del fondo.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Item {
  pub id: String,
  #[serde(rename = "type")]
  pub kind: Kind,
  #[serde(default)]
  pub who: Who,
  #[serde(default)]
  pub fields: Vec<String>,
  pub x: f32,
  pub y: f32,
  pub size: f32,
  pub bg: f32,
}

// Un atajo, con los números de Windows.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct Key {
  pub modifiers: u32,
  pub vk: u32,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Layer {
  pub when: When,
  pub key: Key,
  pub items: Vec<Item>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
  #[serde(default)]
  pub in_menus: bool,
  pub small: Layer,
  pub full: Layer,
}

impl Config {
  fn layers(&self) -> [&Layer; 2] {
    [&self.small, &self.full]
  }
  pub fn keys(&self) -> [Key; 2] {
    self.layers().map(|l| l.key)
  }
}

pub type Texts = HashMap<String, String>;

// --- Cuándo sale ---
// flipped: se ha pulsado su atajo. goal: ha habido un gol y no se ha reanudado el juego.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct Shown {
  flipped: bool,
  goal: bool,
}

impl Shown {
  fn is_on(self, when: When) -> bool {
    if when == When::Always { !self.flipped } else { self.flipped || (when == When::Goal && self.goal) }
  }
  fn press(self, when: When) -> Self {
    if when != When::Always && self.is_on(when) { Self::default() } else { Self { flipped: !self.flipped, ..self } }
  }
}

#[derive(Default)]
pub struct Overlay {
  config: Option<Config>, // None = apagado
  texts: Texts,
  shown: [Shown; 2],
  // Los que se dejan siempre a la vista y se han escondido con su atajo: siguen así la próxima vez.
  pub hidden: [bool; 2],
  // El modo elegido a mano en el panel, y en qué partida.
  pub pick: Option<(u32, i64)>,
  sent: Vec<Element>,
}

impl Overlay {
  pub fn new(hidden: [bool; 2]) -> Self {
    Self { hidden, ..Self::default() }
  }

  pub fn goal(&mut self, goal: bool) {
    self.shown.iter_mut().for_each(|s| s.goal = goal);
  }

  // Los rangos de los demás tienen que estar listos antes de que salga.
  pub fn needs_ranks(&self) -> bool {
    self.config.iter().flat_map(Config::layers).flat_map(|l| &l.items).any(|i| i.kind == Kind::Players)
  }
}

// --- Qué enseña ---
#[derive(Clone, Debug, PartialEq)]
pub struct Element {
  pub id: String,
  pub x: f32,
  pub y: f32,
  pub size: f32,
  pub bg: f32,
  pub model: Model,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Model {
  Players { columns: Vec<String>, rows: Vec<Row> },
  Session(Box<Panel>),
  Score { blue: i64, orange: i64, clock: Option<String> },
  Feed(Vec<Event>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
  pub name: String,
  pub team: i64,
  pub me: bool,
  pub icon: Option<u8>,
  pub sub: String,
  pub cells: Vec<String>,
  pub mmr_is_old: bool, // aún no cuenta tu última partida
  pub boost: Option<i64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
  pub icon: Option<u8>,
  pub mmr: Option<String>,
  pub mmr_is_old: bool, // aún no cuenta tu última partida
  pub net: Option<i64>,
  pub label: String,
  pub record: Option<[usize; 2]>,
  pub streak: Option<(String, bool)>, // y si es de victorias
  pub graph: Vec<i64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Event {
  pub icon: &'static str,
  pub team: Option<i64>,
  pub text: String,
  pub detail: String,
}

struct Data<'a> {
  now: i64,
  live: bool, // jugando; si no, en los menús
  state: &'a Value,
  profiles: &'a BTreeMap<String, Option<Value>>,
  me: &'a str,
  playlist: i64,
  session: &'a Session,
  feed: &'a VecDeque<FeedItem>,
  texts: &'a Texts,
}

// 0 sin rango, 1-18 Bronce I a Campeón III, 19-21 Gran Campeón y 22 SSL: public/ranks/.
struct Rank<'a> {
  tier: &'a str,
  icon: Option<u8>,
  division: &'a str,
  mmr: Option<i64>,
}

fn rank_of(profile: Option<&Value>, playlist: i64) -> Rank<'_> {
  let ranked = profile.and_then(|p| list(&p["segments"]).iter().find(|s| s["type"] == "playlist" && s["attributes"]["playlistId"] == playlist));
  let stats = ranked.map_or(&Value::Null, |s| &s["stats"]);
  let tier = &stats["tier"];
  Rank {
    tier: text(&tier["metadata"]["name"]),
    icon: tier["value"].as_u64().filter(|n| *n <= 22).map(|n| n as u8),
    division: text(&stats["division"]["metadata"]["name"]),
    mmr: stats["rating"]["value"].as_f64().map(|n| n.round() as i64),
  }
}

fn or_dash(value: Option<impl ToString>) -> String {
  value.map_or("—".into(), |v| v.to_string())
}

impl Data<'_> {
  fn text(&self, key: &str) -> String {
    self.texts.get(key).map_or(key, String::as_str).into()
  }

  // None = no hay nada que enseñar.
  fn model(&self, item: &Item) -> Option<Model> {
    let has = |field: &str| item.fields.iter().any(|f| f == field);
    match item.kind {
      Kind::Session => Some(Model::Session(Box::new(self.panel(has)))),
      // En los menús se quedan los de la última partida.
      Kind::Players => self.players(item.who, has),
      Kind::Score if self.live => {
        let game = &self.state["Game"];
        let goals = |team: i64| list(&game["Teams"]).iter().find(|t| t["TeamNum"] == team).map_or(0, |t| int(&t["Score"]));
        let seconds = int(&game["TimeSeconds"]).max(0);
        let overtime = if game["bOvertime"] == true { "+" } else { "" };
        Some(Model::Score { blue: goals(0), orange: goals(1), clock: has("clock").then(|| format!("{overtime}{}:{:02}", seconds / 60, seconds % 60)) })
      }
      Kind::Feed if self.live && !self.feed.is_empty() => Some(Model::Feed(self.feed.iter().take(FEED_ROWS).map(|e| self.event(e)).collect())),
      _ => None,
    }
  }

  fn event(&self, e: &FeedItem) -> Event {
    let text = self.text(e.key).replace("{other}", e.params.other.as_deref().unwrap_or("")).replace("{name}", &e.params.name);
    Event { icon: e.icon, team: e.team, text, detail: e.detail.clone() }
  }

  fn players(&self, who: Who, has: impl Fn(&str) -> bool) -> Option<Model> {
    let all: Vec<_> = list(&self.state["Players"]).iter().filter_map(|p| Some((p, team_of(p)?))).collect();
    let mine = all.iter().find(|(p, _)| p["PrimaryId"] == self.me).map(|(_, team)| *team);
    let mut shown: Vec<_> = all.into_iter().filter(|(p, team)| match who {
      Who::All => true,
      Who::Me => p["PrimaryId"] == self.me,
      Who::Team => Some(*team) == mine,
      Who::Rivals => mine.is_some_and(|mine| mine != *team),
    }).collect();
    let my_team = mine.unwrap_or(0);
    shown.sort_by_key(|(_, team)| *team != my_team); // tu equipo, arriba
    if shown.is_empty() {
      return None;
    }
    let mut columns = vec![];
    if has("mmr") {
      columns.push("MMR".into());
    }
    if has("career") {
      columns.extend(["prof.wins", "prof.goals", "ov.accuracy"].map(|k| self.text(k)));
    }
    if has("stats") {
      columns.extend(["card.score", "stat.goals", "stat.assists", "stat.saves", "card.shotsLabel"].map(|k| self.text(k)));
    }
    let rows = shown.into_iter().map(|(p, team)| {
      let id = text(&p["PrimaryId"]);
      let bot = is_bot(id);
      let profile = self.profiles.get(id);
      let found = profile.and_then(Option::as_ref);
      let rank = rank_of(found, self.playlist);
      let mut sub = String::new();
      if has("rank") {
        sub = match profile {
          _ if bot => self.text("card.bot"),
          None => "…".into(),
          Some(None) => self.text("card.noProfile"),
          Some(_) if rank.tier.is_empty() => self.text("card.unranked"),
          Some(_) => rank.tier.into(),
        };
        if !rank.division.is_empty() {
          sub += &format!(" · {}", rank.division.replace("Division", "Div."));
        }
      }
      let mut cells = vec![];
      if has("mmr") {
        cells.push(or_dash(rank.mmr));
      }
      if has("career") {
        let career = found.and_then(|p| list(&p["segments"]).iter().find(|s| s["type"] == "overview")).map_or(&Value::Null, |s| &s["stats"]);
        let shown = |key: &str| career[key]["displayValue"].as_str();
        cells.extend([or_dash(shown("wins")), or_dash(shown("goals")), or_dash(shown("goalShotRatio").map(|v| format!("{v}%")))]);
      }
      if has("stats") {
        cells.extend(["Score", "Goals", "Assists", "Saves", "Shots"].map(|k| int(&p[k]).to_string()));
      }
      Row {
        name: text(&p["Name"]).into(),
        team,
        me: who != Who::Me && !bot && id == self.me,
        icon: rank.icon.filter(|_| has("rank")),
        sub,
        cells,
        mmr_is_old: !bot && id == self.me && self.session.mmr_is_old(self.playlist, self.now),
        // Solo de tu equipo: el juego no envía el de los rivales.
        boost: p["Boost"].as_f64().filter(|_| self.live && team == my_team && has("boost")).map(|n| n.round().clamp(0.0, 100.0) as i64),
      }
    }).collect();
    Some(Model::Players { columns, rows })
  }

  fn panel(&self, has: impl Fn(&str) -> bool) -> Panel {
    let session = self.session;
    // En partida, el modo que se juega; en los menús, el último jugado.
    let mode = session.mmr_active_playlist.filter(|_| !self.live).unwrap_or(self.playlist);
    let track = session.mmr_session.get(&mode);
    let rank = rank_of(self.profiles.get(self.me).and_then(Option::as_ref), mode);
    let count = |outcome| session.history.iter().filter(|m| m.result == Some(outcome)).count();
    let last = session.history.first().and_then(|m| m.result);
    let streak = session.history.iter().take_while(|m| last.is_some() && m.result == last).count();
    let mode_name = match mode {
      10 => "1v1",
      11 => "2v2",
      13 => "3v3",
      _ => "",
    };
    let mmr_is_old = session.mmr_is_old(mode, self.now);
    let pending = if mmr_is_old && (has("mmr") || has("net")) { self.text("session.pending") } else { String::new() };
    Panel {
      icon: rank.icon.filter(|_| has("rank")),
      mmr: has("mmr").then(|| or_dash(track.map(|t| t.current).or(rank.mmr))),
      mmr_is_old,
      net: has("net").then(|| track.map_or(0, |t| t.current - t.start)),
      label: [mode_name, if has("rank") { rank.tier } else { "" }, &pending].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · "),
      record: has("record").then(|| [count(Outcome::W), count(Outcome::L)]),
      streak: last.filter(|_| has("streak") && streak > 1).map(|last| {
        let letter = self.text(if last == Outcome::W { "result.W" } else { "result.L" });
        (self.text("session.streak").replace("{n}", &streak.to_string()).replace("{type}", &letter), last == Outcome::W)
      }),
      graph: session.mmr_series.get(&mode).filter(|s| has("graph") && s.len() > 1).cloned().unwrap_or_default(),
    }
  }

  fn element(&self, item: &Item) -> Option<Element> {
    Some(Element { id: item.id.clone(), x: item.x, y: item.y, size: item.size, bg: item.bg, model: self.model(item)? })
  }
}

impl Core {
  // Los ajustes. config: None = apagado. texts: los del idioma elegido (i18n.js).
  pub fn set_overlay(&mut self, config: Option<Config>, texts: Texts) {
    let overlay = &mut self.overlay;
    let whens = |c: &Option<Config>| c.as_ref().map(|c| c.layers().map(|l| l.when));
    let (before, after) = (whens(&overlay.config), whens(&config));
    for (n, when) in after.into_iter().flatten().enumerate() {
      match before {
        Some(before) if before[n] == when => {}
        // Al cambiar cuándo sale, lo que se hubiera pulsado antes ya no vale.
        Some(_) => (overlay.shown[n], overlay.hidden[n]) = Default::default(),
        None => overlay.shown[n] = Shown { flipped: when == When::Always && overlay.hidden[n], goal: false },
      }
    }
    (overlay.config, overlay.texts) = (config, texts);
  }

  // Se ha pulsado su atajo. layer: 0 el pequeño, 1 el completo.
  pub fn overlay_key(&mut self, layer: usize) {
    let Overlay { config: Some(config), shown, hidden, .. } = &mut self.overlay else { return };
    let (Some(shown), Some(when)) = (shown.get_mut(layer), config.layers().get(layer).map(|l| l.when)) else { return };
    *shown = shown.press(when);
    if when == When::Always {
      hidden[layer] = shown.flipped;
      self.save_session = true;
    }
  }

  pub fn overlay_is_on(&self) -> bool {
    self.overlay.config.is_some()
  }

  // Lo que tiene que verse ahora, si no es lo mismo que la última vez.
  pub fn take_overlay(&mut self, now: i64) -> Option<Vec<Element>> {
    self.read_state();
    let elements = self.overlay_elements(now);
    (elements != self.overlay.sent).then(|| {
      self.overlay.sent = elements.clone();
      elements
    })
  }

  pub(crate) fn overlay_elements(&self, now: i64) -> Vec<Element> {
    let view = self.game.view();
    let Some(config) = self.overlay.config.as_ref().filter(|c| view.live || c.in_menus) else { return vec![] };
    let data = Data {
      now,
      live: view.live,
      state: self.game.state.as_ref().map_or(&Value::Null, |s| &s.data),
      profiles: &self.lookups.profiles,
      me: &self.game.who_am_i().primary_id,
      playlist: self.overlay.pick.filter(|(number, _)| *number == view.number).map(|(_, mode)| mode).or(view.playlist).unwrap_or(11),
      session: &self.session,
      feed: &self.game.feed,
      texts: &self.overlay.texts,
    };
    let on = config.layers().into_iter().zip(self.overlay.shown).filter(|(layer, shown)| shown.is_on(layer.when));
    on.flat_map(|(layer, _)| &layer.items).filter_map(|item| data.element(item)).collect()
  }

  // El mismo elemento con una partida inventada, para colocarlo en los ajustes.
  pub fn overlay_sample(&self, item: &Item) -> Option<Element> {
    let id = |name: &str| format!("Epic|{name}|0");
    let player = |name: &str, team: i64, [score, goals, assists, saves, shots]: [i64; 5], boost: Option<i64>| {
      json!({ "Name": name, "PrimaryId": id(name), "TeamNum": team, "Score": score, "Goals": goals, "Assists": assists, "Saves": saves, "Shots": shots, "Boost": boost })
    };
    let players = [
      player("RocketFan", 0, [342, 2, 0, 1, 4], Some(64)),
      player("Kairo", 0, [215, 0, 2, 2, 1], Some(33)),
      player("Zephyr", 1, [268, 1, 0, 3, 3], None),
      player("Mako", 1, [154, 0, 1, 1, 2], None),
    ];
    let state = json!({ "Players": players, "Game": { "Teams": [{ "TeamNum": 0, "Score": 2 }, { "TeamNum": 1, "Score": 1 }], "TimeSeconds": 143 } });
    let profile = |tier: i64, rank: &str, division: &str, mmr: i64, [wins, goals, accuracy]: [&str; 3]| {
      let stats = json!({ "tier": { "value": tier, "metadata": { "name": rank } }, "division": { "metadata": { "name": division } }, "rating": { "value": mmr } });
      let career = json!({ "wins": { "displayValue": wins }, "goals": { "displayValue": goals }, "goalShotRatio": { "displayValue": accuracy } });
      Some(json!({ "segments": [{ "type": "playlist", "attributes": { "playlistId": 11 }, "stats": stats }, { "type": "overview", "stats": career }] }))
    };
    let profiles = BTreeMap::from([
      (id("RocketFan"), profile(14, "Diamond II", "Division I", 1015, ["3048", "3348", "28"])),
      (id("Kairo"), profile(9, "Gold III", "Division II", 661, ["1609", "7909", "29"])),
      (id("Zephyr"), profile(19, "Grand Champion I", "Division IV", 1439, ["1987", "2287", "27"])),
      (id("Mako"), profile(21, "Grand Champion III", "Division IV", 1611, ["2399", "8699", "39"])),
    ]);
    let mut session = Session { mmr_active_playlist: Some(11), ..Session::default() };
    session.history = ["W", "W", "L", "W"].into_iter().filter_map(|result| serde_json::from_value(json!({ "id": "", "endedAt": 0, "blueScore": 0, "orangeScore": 0, "result": result })).ok()).collect();
    session.mmr_session.insert(11, Track { start: 997, current: 1015 });
    session.mmr_series.insert(11, vec![997, 1006, 997, 1006, 1015]);
    let event = |icon, team, key, name: &str, other: Option<&str>, detail: &str| {
      FeedItem { id: String::new(), icon, team: Some(team), mine: false, key, params: FeedNames { name: name.into(), other: other.map(Into::into) }, detail: detail.into() }
    };
    let feed = VecDeque::from([
      event("⚽", 0, "feed.goalAssist", "RocketFan", Some("Kairo"), "104 km/h"),
      event("🧤", 1, "feed.save", "Zephyr", None, ""),
      event("💥", 0, "feed.demolish", "Kairo", Some("Mako"), ""),
    ]);
    Data { now: 0, live: true, state: &state, profiles: &profiles, me: &id("RocketFan"), playlist: 11, session: &session, feed: &feed, texts: &self.overlay.texts }.element(item)
  }
}
