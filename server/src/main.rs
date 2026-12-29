// Servidor de rangos: guarda el token de Prime y solo responde "rango de este jugador".
// Solo escucha en esta máquina; llega aquí el Worker de roypara.com por el túnel (README.md).
//
//   GET /rank?id=Epic|abc|0&name=Fulano[&fresh=1]  { segments } con la forma de tracker.gg
//   …&full=1                                       el perfil completo; también sin id: platform=Epic&name=Fulano
//   GET /health                                    estado y caducidad, sin gastar Prime
mod ranks;

use ranks::Ranks;
use rl_prime::Fail;
use std::env;
use std::process::ExitCode;
use std::time::Duration;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

const DAY: Duration = Duration::from_secs(24 * 60 * 60);
const WARN_DAYS: i64 = 7;

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
  if env::args().any(|a| a == "--version") {
    println!("rl-ranks {}", env!("CARGO_PKG_VERSION"));
    return ExitCode::SUCCESS;
  }
  let token = env::var("PRIME_TOKEN").unwrap_or_default().trim().to_string();
  if token.is_empty() || !token.bytes().all(|b| b.is_ascii_graphic()) {
    eprintln!("Falta PRIME_TOKEN, o tiene caracteres que no valen");
    return ExitCode::FAILURE;
  }
  let client = reqwest::Client::builder().user_agent(concat!("rl-ranks/", env!("CARGO_PKG_VERSION"))).build().expect("HTTP client");
  let ranks = Ranks::new(rl_prime::api(client.clone(), token));

  if env::args().any(|a| a == "--check") {
    return match ranks.check_token().await {
      Ok(info) => {
        println!("Acceso hasta: {}", info.expires_at.as_deref().unwrap_or("Prime no lo dice"));
        println!("Cuenta del token: {}", info.account.as_deref().unwrap_or("(el cliente de Prime no ha arrancado: consulta un rango y repite)"));
        ExitCode::SUCCESS
      }
      Err(e) => {
        eprintln!("{}", e.message);
        ExitCode::FAILURE
      }
    };
  }

  let port = env::var("PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8787);
  let listener = match tokio::net::TcpListener::bind(("127.0.0.1", port)).await {
    Ok(listener) => listener,
    Err(e) => {
      eprintln!("No se puede escuchar en el puerto {port}: {e}");
      return ExitCode::FAILURE;
    }
  };
  println!("Servidor de rangos en marcha");
  let router = ranks.router();
  tokio::spawn(async move {
    let mut daily = tokio::time::interval(DAY);
    loop {
      daily.tick().await;
      if let Err(e) = check_expiry(&ranks, &client).await {
        ranks.failed(&e);
      }
    }
  });
  match axum::serve(listener, router).await {
    Ok(()) => ExitCode::SUCCESS,
    Err(e) => {
      eprintln!("{e}");
      ExitCode::FAILURE
    }
  }
}

// Avisa en el registro, y en ALERT_URL si la hay, desde una semana antes de que caduque.
async fn check_expiry(ranks: &Ranks, client: &reqwest::Client) -> Result<(), Fail> {
  let Some(expires_at) = ranks.check_token().await?.expires_at else {
    eprintln!("Prime no dice cuándo caduca el token");
    return Ok(());
  };
  let days = days_left(&expires_at, OffsetDateTime::now_utc());
  if days.is_some_and(|d| d >= WARN_DAYS) {
    println!("Token de Prime válido hasta {expires_at}");
    return Ok(());
  }
  let left = days.map(|d| format!(" ({d} días)")).unwrap_or_default();
  let text = format!("El token de Prime de RL Match Pulse caduca el {expires_at}{left}");
  eprintln!("{text}");
  if let Ok(url) = env::var("ALERT_URL")
    && !url.is_empty()
    && client.post(url).body(text).timeout(Duration::from_secs(10)).send().await.is_err()
  {
    eprintln!("No se ha podido enviar el aviso a ALERT_URL");
  }
  Ok(())
}

fn days_left(expires_at: &str, now: OffsetDateTime) -> Option<i64> {
  let at = OffsetDateTime::parse(expires_at, &Rfc3339).ok()?;
  Some((at - now).whole_seconds().div_euclid(24 * 60 * 60))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn days_until_the_token_expires() {
    let now = OffsetDateTime::parse("2027-01-10T12:00:00Z", &Rfc3339).unwrap();
    assert_eq!(days_left("2027-01-20T00:00:00Z", now), Some(9));
    assert_eq!(days_left("2027-01-10T00:00:00.123+00:00", now), Some(-1));
    assert_eq!(days_left("mañana", now), None);
  }
}
