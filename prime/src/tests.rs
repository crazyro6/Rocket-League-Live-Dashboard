use super::*;

type Calls = Arc<Mutex<Vec<(&'static str, Value)>>>;

// Prime simulado: lo que no tenga respuesta es un HTTP 500.
fn fake(route: impl Fn(&str, &Value) -> Option<(u16, Value)> + Send + Sync + 'static) -> (Api, Calls) {
  let calls = Calls::default();
  let log = calls.clone();
  let api: Api = Arc::new(move |service, body, _| {
    let (http, json) = route(service, &body).unwrap_or((500, json!({})));
    log.lock().unwrap().push((service, body));
    async move { Ok((http, Some(json))) }.boxed()
  });
  (api, calls)
}

fn skill() -> Value {
  json!({ "Playlist": 11, "Tier": 16, "Division": 2, "MMR": 51.75 })
}
fn ok(result: Value) -> Option<(u16, Value)> {
  Some((200, json!({ "Result": result })))
}
fn skills() -> Option<(u16, Value)> {
  ok(json!({ "Skills": [skill()] }))
}
fn last_skill_call(calls: &Calls) -> Value {
  calls.lock().unwrap().iter().rfind(|(s, _)| *s == "Skills/GetPlayerSkill").unwrap().1.clone()
}

#[test]
fn tiers_divisions_and_mmr() {
  let stats = |tier: i64, division: i64| segments(&json!([{ "Playlist": 11, "Tier": tier, "Division": division, "MMR": 51.75 }]))[0]["stats"].clone();
  let names = [0, 1, 8, 18, 21, 22, 23].map(|t| stats(t, 0)["tier"]["metadata"]["name"].as_str().unwrap().to_string());
  assert_eq!(names, ["Unranked", "Bronze I", "Gold II", "Champion III", "Grand Champion III", "Supersonic Legend", "Tier 23"]);
  assert_eq!(stats(16, 2)["division"]["metadata"]["name"], "Division III");
  assert_eq!(stats(0, 0).get("division"), None);
  assert_eq!(stats(16, 0)["rating"]["value"], 1135);
}

#[test]
fn numbers_read_like_the_ones_the_app_always_showed() {
  assert_eq!([0.0, 999.0, 3272.0, 1234567.0].map(thousands), ["0", "999", "3,272", "1,234,567"]);
  assert_eq!([12.25, 12.75, 28.65, 47.3073, 100.0].map(one_decimal), ["12.3", "12.8", "28.6", "47.3", "100.0"]);
}

#[tokio::test]
async fn epic_players_go_straight_to_the_skill_lookup() {
  let (api, calls) = fake(|s, _| if s == "Skills/GetPlayerSkill" { skills() } else { None });
  let p = Prime::default().profile(&api, "Epic|abc|0", "x").await.unwrap();
  assert_eq!(p["segments"][0]["attributes"]["playlistId"], 11);
  assert_eq!(calls.lock().unwrap()[0], ("Skills/GetPlayerSkill", json!({ "PlayerID": "Epic|abc|0" })));
  assert_eq!(p["segments"].as_array().unwrap().len(), 1); // sin totales (500), el rango sale igual
}

#[tokio::test(start_paused = true)]
async fn career_stats_are_reused_by_the_mmr_polling() {
  let (api, calls) = fake(|s, body| match s {
    "Skills/GetPlayerSkill" => skills(),
    _ => ok(json!({ "bHasValue": true, "Value": match body["Stat"].as_str().unwrap() { "Wins" => "3272", "Goals" => "9048", _ => "19126" } })),
  });
  let prime = Prime::default();
  for _ in 0..2 {
    let p = prime.profile(&api, "Epic|career|0", "x").await.unwrap();
    assert_eq!(p["segments"][1], json!({ "type": "overview", "stats": {
      "wins": { "displayValue": "3,272" }, "goals": { "displayValue": "9,048" }, "goalShotRatio": { "displayValue": "47.3" } } }));
  }
  assert_eq!(calls.lock().unwrap().len(), 2 + 3);
  tokio::time::advance(CAREER_TTL).await;
  prime.profile(&api, "Epic|career|0", "x").await.unwrap();
  assert_eq!(calls.lock().unwrap().len(), 5 + 4);
}

#[tokio::test]
async fn other_platforms_resolve_by_linked_id_never_by_name_alone() {
  let user = |id: &str, steam: &str| json!({ "AccountID": id, "LinkedAccounts": [{ "IdentityProvider": "Steam", "AccountID": steam }] });
  let users = json!({ "Users": [user("wrong", "1"), user("right", "2")] });
  let (api, calls) = fake(move |s, _| match s {
    "Resolver/SearchUsers" => ok(users.clone()),
    "Skills/GetPlayerSkill" => skills(),
    _ => None,
  });
  let prime = Prime::default();
  prime.profile(&api, "Steam|2|0", "Same").await.unwrap();
  assert_eq!(last_skill_call(&calls), json!({ "PlayerID": "Epic|right|0" }));
  // No sale en la búsqueda: se pregunta por el ID de la plataforma, y vacío es "no encontrado".
  prime.profile(&api, "Steam|3|0", "Same").await.unwrap();
  assert_eq!(last_skill_call(&calls), json!({ "PlayerID": "Steam|3|0" }));
  let (api, _) = fake(|s, _| ok(if s == "Resolver/SearchUsers" { json!({ "Users": [] }) } else { json!({ "Skills": [] }) }));
  assert_eq!(prime.profile(&api, "Steam|3|0", "Same").await.unwrap_err().status, 404);
}

#[tokio::test]
async fn switch_players_that_the_search_misses_are_not_found() {
  let (api, calls) = fake(|_, _| ok(json!({ "Users": [] })));
  assert_eq!(Prime::default().profile(&api, "Switch|4|0", "x").await.unwrap_err().status, 404);
  assert_eq!(calls.lock().unwrap().len(), 1);
}

fn full() -> Option<(u16, Value)> {
  ok(json!({
    "PlayerData": { "PlayerName": "Fulano", "PresenceState": "Online" },
    "ClubDetails": { "ClubName": "Club", "ClubTag": "CLB", "Members": [{ "PlayerName": "secret" }] },
    "Leaderboards": [{ "LeaderboardID": "Wins", "bHasValue": true, "Value": "3276" }, { "LeaderboardID": "MVPs", "bHasValue": false }],
    "RewardLevels": { "SeasonLevel": 2, "SeasonLevelWins": 7 },
    "Skills": [
      { "Playlist": 11, "Tier": 16, "Division": 2, "MMR": 51.75, "MatchesPlayed": 7, "WinStreak": -4 },
      { "Playlist": 0, "Tier": 0, "Division": 2, "MMR": 51.75, "MatchesPlayed": 0, "WinStreak": 1 },
    ],
  }))
}

#[tokio::test]
async fn full_profile_is_one_request_and_nothing_about_other_people() {
  let (api, calls) = fake(|_, _| full());
  let who = Who::Id { primary_id: "Epic|abc|0".into(), name: String::new() };
  assert_eq!(Prime::default().full_profile(&api, &who).await.unwrap(), json!({
    "playerId": "Epic|abc|0", "name": "Fulano", "club": { "name": "Club", "tag": "CLB" }, "stats": { "Wins": 3276 }, "reward": { "level": 2, "wins": 7 },
    "modes": [
      { "playlist": 11, "tier": 16, "rank": "Champion I", "division": "III", "mmr": 1135, "matches": 7, "streak": -4 },
      { "playlist": 0, "tier": 0, "rank": "Unranked", "division": null, "mmr": 1135, "matches": 0, "streak": 1 },
    ],
  }));
  assert_eq!(calls.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn full_profile_by_name_needs_an_exact_match() {
  let user = |id: &str, name: Value| json!({ "AccountID": id, "LinkedAccounts": [{ "IdentityProvider": "Steam", "AccountID": "1", "DisplayName": name }] });
  let users = json!({ "Users": [user("no", json!("Fulano2")), user("null", Value::Null), user("yes", json!("FULANO"))] });
  let (api, _) = fake(move |s, _| match s {
    "Players/GetFullProfile" => full(),
    "Resolver/ResolveUser" => ok(json!({ "AccountID": "e1" })),
    _ => ok(users.clone()),
  });
  let prime = Prime::default();
  let ask = async |platform: &str, name: &str| prime.full_profile(&api, &Who::Name { platform: platform.into(), name: name.into() }).await;
  assert_eq!(ask("Epic", "fulano").await.unwrap()["playerId"], "Epic|e1|0");
  assert_eq!(ask("Steam", "fulano").await.unwrap()["playerId"], "Epic|yes|0");
  assert_eq!(ask("Steam", "fula").await.unwrap_err().status, 404);
}

#[tokio::test]
async fn errors_keep_a_useful_status_also_inside_http_200() {
  for (http, kind, status) in [(200, "InvalidPlayer", 404), (200, "TimedOut", 502), (403, "AccessExpired", 403), (429, "X", 502)] {
    let (api, _) = fake(move |_, _| Some((http, json!({ "Error": { "Type": kind, "Message": "" } }))));
    assert_eq!(Prime::default().profile(&api, "Epic|abc|0", "x").await.unwrap_err().status, status);
  }
}
