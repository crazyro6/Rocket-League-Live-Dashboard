// Lo que el navegador no puede: el socket TCP de la Stats API del juego, el curl
// del sistema para tracker.gg, y vivir en la bandeja del sistema.
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{ErrorKind, Read};
use std::net::{Shutdown, TcpStream};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};
use tauri::ipc::Channel;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, State, WebviewWindow, WindowEvent, Wry};
use tauri_plugin_window_state::StateFlags;

#[derive(Clone, Serialize)]
#[serde(tag = "kind", content = "text", rename_all = "camelCase")]
enum StreamEvent {
  Chunk(String),
  End,
}

struct AppState {
  next_stream: AtomicU32,
  streams: Mutex<HashMap<u32, TcpStream>>,
  // Cada cuánto se mandan al front los mensajes acumulados del juego.
  interval_ms: AtomicU64,
  close_to_tray: AtomicBool,
  minimized: AtomicBool,
}

struct TrayMenu {
  open: MenuItem<Wry>,
  quit: MenuItem<Wry>,
}

// Lo que Rust necesita de los ajustes; el resto vive en src/settings.js.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Prefs {
  interval_ms: u64,
  close_to_tray: bool,
  always_on_top: bool,
  tray_open: String,
  tray_quit: String,
}

#[tauri::command]
fn set_prefs(window: WebviewWindow, state: State<'_, AppState>, menu: State<'_, TrayMenu>, prefs: Prefs) {
  state.interval_ms.store(prefs.interval_ms, Relaxed);
  state.close_to_tray.store(prefs.close_to_tray, Relaxed);
  let _ = window.set_always_on_top(prefs.always_on_top);
  let _ = menu.open.set_text(prefs.tray_open);
  let _ = menu.quit.set_text(prefs.tray_quit);
}

// Manda lo acumulado. Un carácter UTF-8 (una tilde en un nombre) puede llegar partido
// entre dos lecturas: lo que falta por completar se queda para la siguiente.
fn flush(pending: &mut Vec<u8>, on_event: &Channel<StreamEvent>) -> bool {
  let ready = match std::str::from_utf8(pending) {
    Err(e) if e.error_len().is_none() => e.valid_up_to(),
    _ => pending.len(),
  };
  if ready == 0 {
    return true;
  }
  let text = String::from_utf8_lossy(&pending[..ready]).into_owned();
  pending.drain(..ready);
  on_event.send(StreamEvent::Chunk(text)).is_ok()
}

// Abre la Stats API y manda los mensajes al front por `on_event`, hasta que el juego
// cierra (End). El front reconecta solo.
// (async) = fuera del hilo de la ventana: con el juego cerrado, Windows tarda ~2 s en
// rechazar la conexión y la app se congelaba en cada intento.
#[tauri::command(async)]
fn stats_connect(app: AppHandle, state: State<'_, AppState>, port: u16, on_event: Channel<StreamEvent>) -> Result<u32, String> {
  let mut socket = TcpStream::connect(("127.0.0.1", port)).map_err(|e| e.to_string())?;
  // Para mandar lo que quede aunque el juego se calle.
  socket.set_read_timeout(Some(Duration::from_millis(200))).map_err(|e| e.to_string())?;
  let id = state.next_stream.fetch_add(1, Relaxed);
  state.streams.lock().unwrap().insert(id, socket.try_clone().map_err(|e| e.to_string())?);
  std::thread::spawn(move || {
    let state = app.state::<AppState>();
    let mut buf = vec![0u8; 64 * 1024];
    let mut pending = Vec::new();
    let mut last = Instant::now();
    loop {
      // Se lee siempre al momento, aunque se mande agrupado: si se llenara el búfer
      // del socket, el juego tendría que esperar por nosotros.
      match socket.read(&mut buf) {
        Ok(0) => break,
        Ok(n) => pending.extend_from_slice(&buf[..n]),
        Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
        Err(_) => break,
      }
      if !pending.is_empty() && last.elapsed().as_millis() as u64 >= state.interval_ms.load(Relaxed) {
        last = Instant::now();
        if !flush(&mut pending, &on_event) {
          break;
        }
      }
    }
    flush(&mut pending, &on_event);
    state.streams.lock().unwrap().remove(&id);
    let _ = on_event.send(StreamEvent::End);
  });
  Ok(id)
}

#[tauri::command]
fn stats_disconnect(state: State<'_, AppState>, id: u32) {
  if let Some(socket) = state.streams.lock().unwrap().remove(&id) {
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

// Con la ventana minimizada o en la bandeja, WebView2 deja de pintar y suelta la memoria que puede;
// el JS sigue vivo para el historial y el MMR.
fn set_webview_awake(window: &WebviewWindow, awake: bool) {
  #[cfg(windows)]
  let _ = window.with_webview(move |webview| unsafe {
    use webview2_com::Microsoft::Web::WebView2::Win32::*;
    use windows_core::Interface;
    let controller = webview.controller();
    let _ = controller.SetIsVisible(awake);
    if let Ok(core) = controller.CoreWebView2().and_then(|c| c.cast::<ICoreWebView2_19>()) {
      let _ = core.SetMemoryUsageTargetLevel(if awake { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL } else { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW });
    }
  });
}

fn show_main(app: &AppHandle) {
  if let Some(window) = app.get_webview_window("main") {
    set_webview_awake(&window, true);
    let _ = window.show();
    let _ = window.unminimize();
    let _ = window.set_focus();
  }
}

fn hide_main(app: &AppHandle) {
  if let Some(window) = app.get_webview_window("main") {
    let _ = window.hide();
    set_webview_awake(&window, false);
  }
}

// Por debajo del juego: si falta CPU, espera la app. Los procesos de WebView2 lo heredan.
fn lower_priority() {
  #[cfg(windows)]
  {
    #[link(name = "kernel32")]
    unsafe extern "system" {
      fn GetCurrentProcess() -> isize;
      fn SetPriorityClass(process: isize, class: u32) -> i32;
    }
    const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x4000;
    unsafe { SetPriorityClass(GetCurrentProcess(), BELOW_NORMAL_PRIORITY_CLASS) };
  }
}

pub fn run() {
  lower_priority();
  tauri::Builder::default()
    // Primero: si ya está en la bandeja, abrirla otra vez solo enseña la ventana.
    .plugin(tauri_plugin_single_instance::init(|app, _, _| show_main(app)))
    .plugin(tauri_plugin_window_state::Builder::default().with_state_flags(StateFlags::SIZE | StateFlags::POSITION | StateFlags::MAXIMIZED).build())
    .plugin(tauri_plugin_http::init())
    .plugin(tauri_plugin_opener::init())
    .plugin(tauri_plugin_autostart::Builder::new().arg("--minimized").build())
    .manage(AppState { next_stream: AtomicU32::new(0), streams: Mutex::default(), interval_ms: AtomicU64::new(250), close_to_tray: AtomicBool::new(true), minimized: AtomicBool::new(false) })
    .setup(|app| {
      let open = MenuItem::with_id(app, "open", "Open", true, None::<&str>)?;
      let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
      TrayIconBuilder::new()
        .icon(tauri::include_image!("icons/tray.png"))
        .tooltip("RL Match Pulse")
        .menu(&Menu::with_items(app, &[&open, &quit])?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| if event.id() == "quit" { app.exit(0) } else { show_main(app) })
        .on_tray_icon_event(|tray, event| {
          if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
            show_main(tray.app_handle());
          }
        })
        .build(app)?;
      app.manage(TrayMenu { open, quit });
      // La ventana nace oculta (tauri.conf.json); con el arranque de Windows se queda en la bandeja.
      if std::env::args().any(|a| a == "--minimized") {
        hide_main(app.handle());
      } else {
        show_main(app.handle());
      }
      Ok(())
    })
    .on_window_event(|window, event| {
      let state = window.state::<AppState>();
      match event {
        WindowEvent::CloseRequested { api, .. } if state.close_to_tray.load(Relaxed) => {
          api.prevent_close();
          hide_main(window.app_handle());
        }
        // Minimizar y restaurar llegan como cambio de tamaño.
        WindowEvent::Resized(_) => {
          let minimized = window.is_minimized().unwrap_or(false);
          if state.minimized.swap(minimized, Relaxed) != minimized {
            if let Some(webview) = window.app_handle().get_webview_window("main") {
              set_webview_awake(&webview, !minimized);
            }
          }
        }
        _ => {}
      }
    })
    .invoke_handler(tauri::generate_handler![stats_connect, stats_disconnect, tracker_fetch, set_prefs])
    .run(tauri::generate_context!())
    .expect("error while running tauri application");
}
