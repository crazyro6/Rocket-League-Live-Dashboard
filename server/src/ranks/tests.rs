use super::*;
use axum::body::Body;
use axum::http::Request;
use http_body_util::BodyExt;
use tower::ServiceExt;

type Reply = Option<(u16, Value)>;

struct Server {
  ranks: Ranks,
  calls: Arc<Mutex<Vec<&'static str>>>,
}

// El servidor de verdad con Prime simulado: lo que no tenga respuesta es un HTTP 500.
fn start(route: impl Fn(&str, &Value) -> Reply + Send + Sync + 'static) -> Server {
  let calls = Arc::new(Mutex::new(vec![]));
  let log = calls.clone();
  let api: Api = Arc::new(move |service, body, _| {
    log.lock().unwrap().push(service);
    let (http, json) = route(service, &body).unwrap_or((500, json!({})));
    async move {
      tokio::time::sleep(Duration::from_millis(1)).await; // como la red: da tiempo a que otro pregunte
      Ok((http, Some(json)))
    }
    .boxed()
  });
  Server { ranks: Ranks::new(api), calls }
}

impl Server {
  async fn send(&self, method: &str, path: &str, ip: &str) -> (u16, Value) {
    let req = Request::builder().method(method).uri(path.replace('|', "%7C")).header("x-client-ip", ip).body(Body::empty()).unwrap();
    let res = self.ranks.router().oneshot(req).await.unwrap();
    let code = res.status().as_u16();
    assert_eq!(res.headers().contains_key("retry-after"), code == 429);
    (code, serde_json::from_slice(&res.into_body().collect().await.unwrap().to_bytes()).unwrap())
  }
  async fn get(&self, path: &str) -> (u16, Value) {
    self.send("GET", path, "1.1.1.1").await
  }
  fn spent(&self) -> usize {
    self.calls.lock().unwrap().len()
  }
  fn lookups(&self) -> usize {
    self.calls.lock().unwrap().iter().filter(|s| **s == "Skills/GetPlayerSkill").count()
  }
}

fn ok(result: Value) -> Reply {
  Some((200, json!({ "Result": result })))
}
fn skills(service: &str, _: &Value) -> Reply {
  if service == "Skills/GetPlayerSkill" { ok(json!({ "Skills": [{ "Playlist": 11, "Tier": 16, "Division": 2, "MMR": 51.75 }] })) } else { None }
}
async fn tick(seconds: u64) {
  tokio::time::advance(Duration::from_secs(seconds)).await;
}

#[tokio::test(start_paused = true)]
async fn answers_a_rank_caches_it_and_lets_fresh_through_every_30_s() {
  let s = start(skills);
  let (code, body) = s.get("/rank?id=Epic|a1|0&name=x").await;
  assert_eq!((code, &body["segments"][0]["stats"]["rating"]["value"]), (200, &json!(1135)));
  s.get("/rank?id=Epic|a1|0&name=x&fresh=1").await;
  assert_eq!(s.lookups(), 1);
  tick(31).await;
  s.get("/rank?id=Epic|a1|0&name=x").await;
  assert_eq!(s.lookups(), 1);
  s.get("/rank?id=Epic|a1|0&name=x&fresh=1").await;
  assert_eq!(s.lookups(), 2);
  tick(16 * 60).await;
  s.get("/rank?id=Epic|a1|0&name=x").await;
  assert_eq!(s.lookups(), 3);
}

#[tokio::test(start_paused = true)]
async fn several_requests_for_the_same_player_are_one_lookup() {
  let s = start(skills);
  let ask = || s.get("/rank?id=Epic|b1|0");
  let (a, b, c) = tokio::join!(ask(), ask(), ask());
  assert_eq!([a.0, b.0, c.0], [200; 3]);
  assert_eq!(s.lookups(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_lookup_goes_on_if_the_client_leaves() {
  let s = start(skills);
  assert!(tokio::time::timeout(Duration::from_micros(1), s.get("/rank?id=Epic|b2|0")).await.is_err());
  tick(1).await;
  assert_eq!(s.get("/rank?id=Epic|b2|0").await.0, 200);
  assert_eq!(s.lookups(), 1);
}

#[tokio::test(start_paused = true)]
async fn only_valid_players_and_only_these_routes_reach_prime() {
  let s = start(|_, _| None);
  let long = "a".repeat(65);
  for q in ["", "?id=Epic", "?id=Epic|a/../b|0", "?id=Epic|a|0|0", &format!("?id=Epic|{long}|0"), "?id=Steam|1|0", "?id=Unknown|1|0&name=x", &format!("?id=Epic|a|0&name={long}"), "?id=Epic|a|0&name=a%0Ab"] {
    assert_eq!(s.get(&format!("/rank{q}")).await.0, 400, "{q}");
  }
  assert_eq!(s.get("/Bans/BanSelf").await, (404, json!({ "error": "not found" })));
  assert_eq!(s.send("POST", "/rank?id=Epic|a|0", "1.1.1.1").await.0, 405);
  assert_eq!(s.spent(), 0);
}

#[tokio::test(start_paused = true)]
async fn not_found_is_remembered_but_not_for_the_right_name() {
  let s = start(|service, body| match service {
    "Resolver/SearchUsers" if body["SearchTerm"] == "good" => ok(json!({ "Users": [{ "AccountID": "right", "LinkedAccounts": [{ "IdentityProvider": "Steam", "AccountID": "7" }] }] })),
    "Resolver/SearchUsers" => ok(json!({ "Users": [] })),
    "Skills/GetPlayerSkill" if body["PlayerID"] != "Epic|right|0" => ok(json!({ "Skills": [] })),
    _ => skills(service, body),
  });
  for _ in 0..2 {
    assert_eq!(s.get("/rank?id=Steam|7|0&name=wrong").await, (404, json!({ "error": "player not found" })));
  }
  assert_eq!(s.lookups(), 1);
  assert_eq!(s.get("/rank?id=Steam|7|0&name=good").await.0, 200);
}

#[tokio::test(start_paused = true)]
async fn full_profile_by_id_or_by_name_cached_apart_from_the_rank() {
  let s = start(|service, body| match service {
    "Resolver/ResolveUser" if body["User"] == "Fulano" => ok(json!({ "AccountID": "h1" })),
    "Resolver/ResolveUser" => Some((200, json!({ "Error": { "Type": "InvalidPlayer" } }))),
    "Players/GetFullProfile" => ok(json!({ "PlayerData": { "PlayerName": "Fulano" } })),
    _ => skills(service, body),
  });
  let (code, body) = s.get("/rank?full=1&platform=Epic&name=Fulano").await;
  assert_eq!((code, &body["playerId"], &body["name"]), (200, &json!("Epic|h1|0"), &json!("Fulano")));
  let spent = s.spent();
  s.get("/rank?full=1&platform=Epic&name=FULANO").await;
  assert_eq!(s.spent(), spent);
  assert!(s.get("/rank?id=Epic|h1|0").await.1["segments"].is_array());
  assert_eq!(s.get("/rank?id=Epic|h1|0&full=1").await.1["name"], "Fulano");
  assert_eq!(s.get("/rank?full=1&platform=Epic&name=otro").await.0, 404);
  for q in ["full=1&platform=Switch&name=x", "full=1&platform=Epic", "platform=Epic&name=x", "full=1&name=x"] {
    assert_eq!(s.get(&format!("/rank?{q}")).await.0, 400, "{q}");
  }
}

#[tokio::test(start_paused = true)]
async fn a_refused_token_pauses_prime_and_never_shows_why_to_the_client() {
  let s = start(|_, _| Some((403, json!({ "Error": { "Type": "AccessExpired" } }))));
  for id in ["c1", "c2"] {
    assert_eq!(s.get(&format!("/rank?id=Epic|{id}|0")).await, (503, json!({ "error": "unavailable" })));
  }
  assert_eq!(s.lookups(), 1);
  assert_eq!(s.get("/health").await, (503, json!({ "ok": false, "expiresAt": null, "lastError": "AccessExpired" })));
  tick(6 * 60).await;
  s.get("/rank?id=Epic|c1|0").await;
  assert_eq!(s.lookups(), 2);
}

#[tokio::test(start_paused = true)]
async fn a_single_failure_is_about_that_player_and_several_in_a_row_are_an_outage() {
  let down = Arc::new(Mutex::new(true));
  let flag = down.clone();
  let s = start(move |service, body| if *flag.lock().unwrap() { None } else { skills(service, body) });
  for code in [502, 502, 502, 502, 503, 503] {
    assert_eq!(s.get("/rank?id=Epic|g1|0").await.0, code);
  }
  *down.lock().unwrap() = false;
  assert_eq!(s.get("/rank?id=Epic|g1|0").await.0, 200);
  assert_eq!(s.get("/health").await.0, 200);
}

#[tokio::test(start_paused = true)]
async fn limits_per_ip_and_in_total_for_one_minute() {
  let s = start(skills);
  for _ in 0..60 {
    assert_eq!(s.get("/rank?id=Epic|d1|0").await.0, 200);
  }
  assert_eq!(s.get("/rank?id=Epic|d1|0").await.0, 429);
  assert_eq!(s.send("GET", "/rank?id=Epic|d1|0", "2.2.2.2").await.0, 200);
  let mut i = 0;
  while s.send("GET", &format!("/rank?id=Epic|e{i}|0"), &format!("3.3.3.{i}")).await.0 == 200 {
    i += 1;
  }
  assert!((120..125).contains(&s.spent()), "{}", s.spent());
  assert_eq!(s.send("GET", "/rank?id=Epic|d1|0", "2.2.2.2").await.0, 200); // lo guardado sigue saliendo
  tick(60).await;
  assert_eq!(s.get("/rank?id=Epic|f1|0").await.0, 200);
}

#[tokio::test(start_paused = true)]
async fn health_spends_nothing_and_knows_when_the_token_expires() {
  let s = start(|service, _| match service {
    "Authorizations/GetAuthorizationInfo" => ok(json!({ "ExpiresAt": "2027-01-20T00:00:00Z" })),
    _ => ok(json!({ "Client": { "PlayerID": "Epic|second|0" } })),
  });
  assert_eq!(s.ranks.check_token().await.unwrap().account.as_deref(), Some("Epic|second|0"));
  let spent = s.spent();
  assert_eq!(s.get("/health").await, (200, json!({ "ok": true, "expiresAt": "2027-01-20T00:00:00Z", "lastError": null })));
  assert_eq!(s.spent(), spent);
}

#[test]
fn an_ipv6_home_counts_as_one_client() {
  assert_eq!(client_key("2001:db8:1:2:aaaa::1"), client_key("2001:db8:1:2:bbbb:0:0:2"));
  assert_eq!(client_key("1.2.3.4"), "1.2.3.4");
}
