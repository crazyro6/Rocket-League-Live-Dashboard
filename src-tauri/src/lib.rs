// Lo que antes hacía proxy.js y el navegador no puede: abrir el socket TCP de la
// Stats API del juego y lanzar el curl del sistema para tracker.gg.
use serde::Serialize;
use std::collections::HashMap;
use std::io::Read;
use std::net::{Shutdown, TcpStream};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};

#[derive(Clone, Serialize)]
#[serde(tag = "kind", content = "text", rename_all = "camelCase")]
enum StreamEvent {
  Chunk(String),
  End,
}

#[derive(Default)]
struct Streams {
  next: AtomicU32,
  open: Mutex<HashMap<u32, TcpStream>>,
}

// Puerto de DefaultStatsAPI.ini. RL_STATS_ADDR solo sirve para probar con un juego simulado.
fn stats_addr() -> String {
  std::env::var("RL_STATS_ADDR").unwrap_or_else(|_| "127.0.0.1:49123".into())
}

// Abre la Stats API y manda cada trozo al front por `on_event`, hasta que el juego
// cierra (End). El front reconecta solo, como hacía con /rl.
// (async) = fuera del hilo de la ventana: con el juego cerrado, Windows tarda ~2 s en
// rechazar la conexión y la app se congelaba en cada intento.
#[tauri::command(async)]
fn stats_connect(app: AppHandle, streams: State<'_, Streams>, on_event: Channel<StreamEvent>) -> Result<u32, String> {
  let mut socket = TcpStream::connect(stats_addr()).map_err(|e| e.to_string())?;
  let id = streams.next.fetch_add(1, Ordering::Relaxed);
  streams.open.lock().unwrap().insert(id, socket.try_clone().map_err(|e| e.to_string())?);
  std::thread::spawn(move || {
    let mut buf = vec![0u8; 128 * 1024];
    let mut pending = Vec::new();
    while let Ok(n) = socket.read(&mut buf) {
      if n == 0 {
        break;
      }
      pending.extend_from_slice(&buf[..n]);
      // Un carácter UTF-8 (una tilde en un nombre) puede llegar partido entre dos lecturas: se guarda para la siguiente.
      let ready = match std::str::from_utf8(&pending) {
        Err(e) if e.error_len().is_none() => e.valid_up_to(),
        _ => pending.len(),
      };
      let text = String::from_utf8_lossy(&pending[..ready]).into_owned();
      pending.drain(..ready);
      if on_event.send(StreamEvent::Chunk(text)).is_err() {
        break;
      }
      // El juego manda hasta 120 mensajes/s: se dejan juntar para pintar unas 10 veces por segundo, sin perder ninguno.
      std::thread::sleep(std::time::Duration::from_millis(100));
    }
    app.state::<Streams>().open.lock().unwrap().remove(&id);
    let _ = on_event.send(StreamEvent::End);
  });
  Ok(id)
}

#[tauri::command]
fn stats_disconnect(streams: State<'_, Streams>, id: u32) {
  if let Some(socket) = streams.open.lock().unwrap().remove(&id) {
    let _ = socket.shutdown(Shutdown::Both);
  }
}

// curl del sistema a propósito: Cloudflare bloquea otros clientes por su huella TLS.
// Solo acepta la API de perfiles de tracker.gg, para que la web no pueda lanzar otra cosa.
#[tauri::command]
async fn tracker_fetch(url: String) -> Result<String, String> {
  const ALLOWED: &str = "https://api.tracker.gg/api/v2/rocket-league/standard/profile/";
  const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36";
  if !url.starts_with(ALLOWED) {
    return Err("URL not allowed".into());
  }
  tauri::async_runtime::spawn_blocking(move || {
    let mut cmd = std::process::Command::new("curl");
    cmd.args(["-s", "-S", "--compressed", "-w", "\n__HTTP_STATUS__:%{http_code}", "-A", UA])
      .args(["-H", "Accept: application/json, text/plain, */*", "-H", "Accept-Language: en-US,en;q=0.9"])
      .args(["-H", "Origin: https://rocketleague.tracker.network", "-H", "Referer: https://rocketleague.tracker.network/"])
      .arg(&url);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut cmd, 0x0800_0000); // sin ventana de consola
    let out = cmd.output().map_err(|e| format!("curl failed to start: {e}"))?;
    if !out.status.success() {
      return Err(format!("curl exited {}: {}", out.status, String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
  })
  .await
  .map_err(|e| e.to_string())?
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
  tauri::Builder::default()
    .plugin(tauri_plugin_http::init())
    .plugin(tauri_plugin_opener::init())
    .plugin(tauri_plugin_autostart::Builder::new().arg("--minimized").build())
    .setup(|app| {
      // Abierta por el arranque con Windows: se queda minimizada en la barra de tareas.
      if std::env::args().any(|a| a == "--minimized") {
        if let Some(window) = app.get_webview_window("main") {
          let _ = window.minimize();
        }
      }
      Ok(())
    })
    .manage(Streams::default())
    .invoke_handler(tauri::generate_handler![stats_connect, stats_disconnect, tracker_fetch])
    .run(tauri::generate_context!())
    .expect("error while running tauri application");
}
