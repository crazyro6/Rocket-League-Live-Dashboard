// Lo que el navegador no puede: grabar la partida (recorder.rs), el curl del sistema
// para tracker.gg, guardar las sesiones en disco y vivir en la bandeja del sistema.
mod overlay;
mod recorder;

use overlay::Overlay;
use recorder::{Message, Recorder, now_ms};
use serde::Deserialize;
use std::io::Write;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Duration;
use tauri::ipc::Channel;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Manager, RunEvent, State, WebviewWindow, WebviewWindowBuilder, WindowEvent, Wry};
use tauri_plugin_updater::UpdaterExt;
use tauri_plugin_window_state::{AppHandleExt, StateFlags};

const WINDOW_STATE: StateFlags = StateFlags::SIZE.union(StateFlags::POSITION).union(StateFlags::MAXIMIZED);

struct AppState {
  close_to_tray: AtomicBool,
  minimized: AtomicBool,
  // Arrancó con Windows: la ventana solo se abre para leer los ajustes, sin enseñarse.
  boot_hidden: AtomicBool,
  mmr_source: Mutex<Option<MmrSource>>,
  overlay: AtomicBool,
}

struct TrayMenu {
  open: MenuItem<Wry>,
  quit: MenuItem<Wry>,
}

// De dónde sale tu MMR, para mirarlo tras cada partida cuando no hay ventana.
#[derive(Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
enum MmrSource {
  Prime { token: String, player_id: String },
  Server { url: String },
}

// Lo que Rust necesita de los ajustes; el resto vive en src/settings.js.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Prefs {
  interval_ms: u64,
  port: u16,
  close_to_tray: bool,
  always_on_top: bool,
  tray_open: String,
  tray_quit: String,
  mmr_source: Option<MmrSource>,
  // Los atajos del overlay (pequeño y completo), o nada si está apagado.
  overlay: Option<[overlay::Key; 2]>,
}

#[tauri::command]
fn set_prefs(window: WebviewWindow, state: State<'_, AppState>, recorder: State<'_, Recorder>, overlay: State<'_, Overlay>, menu: State<'_, TrayMenu>, prefs: Prefs) {
  state.overlay.store(prefs.overlay.is_some(), Relaxed);
  overlay.set_keys(prefs.overlay);
  recorder.interval_ms.store(prefs.interval_ms, Relaxed);
  recorder.port.store(prefs.port, Relaxed);
  state.close_to_tray.store(prefs.close_to_tray, Relaxed);
  *state.mmr_source.lock().unwrap() = prefs.mmr_source;
  let _ = window.set_always_on_top(prefs.always_on_top);
  let _ = menu.open.set_text(prefs.tray_open);
  let _ = menu.quit.set_text(prefs.tray_quit);
  if state.boot_hidden.swap(false, Relaxed) {
    close_main(window.app_handle());
  }
}

// El front pide lo grabado y lo que vaya llegando.
#[tauri::command]
fn attach(recorder: State<'_, Recorder>, on_messages: Channel<Vec<Message>>) -> bool {
  recorder.attach(on_messages)
}

// Lo que recibió la ventana al abrirse ya está en el historial.
#[tauri::command]
fn confirm(recorder: State<'_, Recorder>) {
  recorder.confirm();
}

// --- Overlay (overlay.rs) ---
// Los píxeles van tal cual en el cuerpo, y lo demás en la cabecera "overlay".
#[tauri::command]
fn overlay_paint(overlay: State<'_, Overlay>, request: tauri::ipc::Request<'_>) -> Result<(), String> {
  let spec = request.headers().get("overlay").and_then(|h| h.to_str().ok()).ok_or("no header")?;
  let tauri::ipc::InvokeBody::Raw(rgba) = request.body() else { return Err("not raw".into()) };
  overlay.paint(overlay::Paint::new(spec, rgba).ok_or("bad image")?);
  Ok(())
}

#[tauri::command]
fn overlay_keep(overlay: State<'_, Overlay>, ids: Vec<String>) {
  overlay.keep(ids);
}

#[tauri::command]
fn overlay_game(overlay: State<'_, Overlay>) -> Option<overlay::Size> {
  overlay.game()
}

#[tauri::command]
fn overlay_key_free(key: overlay::Key) -> bool {
  overlay::key_is_free(key)
}

// --- Historial de sesiones: un JSON en la carpeta de datos de la app ---
fn data_file(app: &AppHandle, name: &str) -> Result<PathBuf, String> {
  let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
  std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
  Ok(dir.join(name))
}

// None = todavía no hay archivo. Un error de lectura es otra cosa: el front no debe pisarlo.
#[tauri::command]
fn sessions_load(app: AppHandle) -> Result<Option<String>, String> {
  match std::fs::read_to_string(data_file(&app, "sessions.json")?) {
    Ok(text) => Ok(Some(text)),
    Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
    Err(e) => Err(e.to_string()),
  }
}

#[tauri::command]
fn sessions_save(app: AppHandle, text: String) -> Result<(), String> {
  recorder::write_file(&data_file(&app, "sessions.json")?, &text).map_err(|e| e.to_string())
}

// La copia de seguridad va a Descargas. Devuelve la ruta.
#[tauri::command]
fn backup_save(app: AppHandle, name: String, text: String) -> Result<PathBuf, String> {
  if !name.ends_with(".json") || name.contains(['/', '\\', ':']) {
    return Err("invalid name".into());
  }
  let file = app.path().download_dir().map_err(|e| e.to_string())?.join(name);
  recorder::write_file(&file, &text).map_err(|e| e.to_string())?;
  Ok(file)
}

// --- Actualizar ---
// Descarga la última versión, comprueba su firma y la instala sin ventanas. No vuelve si va bien:
// la app se cierra y el instalador la abre otra vez. `on_progress` recibe el porcentaje.
#[tauri::command]
async fn update_install(app: AppHandle, on_progress: Channel<u64>) -> Result<(), String> {
  let handle = app.clone();
  let update = app
    .updater_builder()
    // Los argumentos los ponemos aquí: el plugin repetiría --minimized y no se vería la ventana.
    .restart_after_install(false)
    .installer_args(["/R", "/NS"]) // abrirla al acabar, y no volver a poner el acceso directo del escritorio
    .on_before_exit(move || {
      let _ = handle.save_window_state(WINDOW_STATE);
      handle.cleanup_before_exit();
    })
    .build()
    .map_err(|e| e.to_string())?
    .check()
    .await
    .map_err(|e| e.to_string())?
    .ok_or("no update")?;
  let (mut done, mut last) = (0, 0);
  let progress = |chunk: usize, total: Option<u64>| {
    done += chunk as u64;
    let percent = done * 100 / total.unwrap_or(0).max(done).max(1);
    if total.is_some() && percent != last {
      last = percent;
      let _ = on_progress.send(percent);
    }
  };
  update.download_and_install(progress, || {}).await.map_err(|e| e.to_string())
}

// --- curl ---
const TRACKER_API: &str = "https://api.tracker.gg/api/v2/rocket-league/standard/profile/";

// Devuelve el cuerpo seguido de "\n__HTTP_STATUS__:200". `config` va por la entrada
// estándar, para que un token no se vea en la lista de procesos.
fn curl(args: &[&str], config: &str) -> Result<String, String> {
  let mut cmd = std::process::Command::new("curl");
  cmd.args(["-s", "-S", "--compressed", "--max-time", "30", "-w", "\n__HTTP_STATUS__:%{http_code}", "-K", "-"]).args(args);
  cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
  #[cfg(windows)]
  std::os::windows::process::CommandExt::creation_flags(&mut cmd, 0x0800_0000); // sin ventana de consola
  let mut child = cmd.spawn().map_err(|e| format!("curl failed to start: {e}"))?;
  if let Some(mut stdin) = child.stdin.take() {
    let _ = stdin.write_all(config.as_bytes());
  }
  let out = child.wait_with_output().map_err(|e| e.to_string())?;
  if !out.status.success() {
    return Err(format!("curl exited {}: {}", out.status, String::from_utf8_lossy(&out.stderr).trim()));
  }
  Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

// curl del sistema a propósito: Cloudflare bloquea otros clientes por su huella TLS.
// Solo acepta la API de perfiles de tracker.gg, para que la web no pueda lanzar otra cosa.
fn tracker_get(url: &str) -> Result<String, String> {
  const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36";
  if !url.starts_with(TRACKER_API) {
    return Err("URL not allowed".into());
  }
  curl(&["-A", UA, "-H", "Accept: application/json, text/plain, */*", "-H", "Accept-Language: en-US,en;q=0.9",
    "-H", "Origin: https://rocketleague.tracker.network", "-H", "Referer: https://rocketleague.tracker.network/", url], "")
}

#[tauri::command]
async fn tracker_fetch(url: String) -> Result<String, String> {
  tauri::async_runtime::spawn_blocking(move || tracker_get(&url)).await.map_err(|e| e.to_string())?
}

// --- MMR sin ventana ---
const RANK_SERVER: &str = "https://roypara.com/api/rank?";

fn fetch_mmr(source: &MmrSource) -> Option<String> {
  let (key, path, out) = match source {
    MmrSource::Prime { token, player_id } => {
      if token.chars().any(|c| c == '"' || c == '\\' || c.is_control()) {
        return None;
      }
      let body = serde_json::json!({ "PlayerID": player_id }).to_string();
      let args = ["-X", "QUERY", "-H", "Content-Type: application/json", "-d", &body, "https://prime.rocketplanet.gg/Skills/GetPlayerSkill"];
      ("prime", "/Result/Skills", curl(&args, &format!("header = \"Authorization: Bearer {token}\"\n")).ok()?)
    }
    MmrSource::Server { url } if url.starts_with(RANK_SERVER) => ("server", "/segments", curl(&[url], "").ok()?),
    MmrSource::Server { .. } => return None,
  };
  mmr_message(key, path, &out)
}

// {"Event":"Mmr","Data":{"prime":[Skills]}} o {"server":[segmentos]}, solo con lo que cambia
// de verdad. Se escribe a mano: el grabador espera "Event" delante y json! ordena las claves.
fn mmr_message(key: &str, path: &str, out: &str) -> Option<String> {
  let mut json: serde_json::Value = serde_json::from_str(out.strip_suffix("\n__HTTP_STATUS__:200")?).ok()?;
  let mut list = json.pointer_mut(path)?.take();
  if key == "server" {
    list.as_array_mut()?.retain(|s| s["type"] == "playlist");
  }
  Some(format!(r#"{{"Event":"Mmr","Data":{{"{key}":{list}}}}}"#))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn mmr_replies_become_messages_the_recorder_keeps() {
    let prime = "{\"Result\":{\"Skills\":[{\"Playlist\":11,\"MMR\":50.5}]}}\n__HTTP_STATUS__:200";
    let msg = mmr_message("prime", "/Result/Skills", prime).unwrap();
    assert_eq!(recorder::event_name(&msg), Some("Mmr"));
    assert_eq!(serde_json::from_str::<serde_json::Value>(&msg).unwrap()["Data"]["prime"][0]["MMR"], 50.5);
    let server = "{\"segments\":[{\"type\":\"overview\"},{\"type\":\"playlist\"}]}\n__HTTP_STATUS__:200";
    assert!(mmr_message("server", "/segments", server).unwrap().ends_with(r#"{"server":[{"type":"playlist"}]}}"#));
    assert_eq!(mmr_message("server", "/segments", "{\"error\":\"unavailable\"}\n__HTTP_STATUS__:503"), None);
    assert_eq!(mmr_message("prime", "/Result/Skills", "{\"Error\":{}}\n__HTTP_STATUS__:401"), None);
    assert_eq!(mmr_message("prime", "/Result/Skills", "{\"Error\":{}}\n__HTTP_STATUS__:200"), None);
  }
}

// Tu MMR cambia ~1 min después de la partida. Sin ventana se mira al empezar (para tener
// de dónde partir) y, al acabar, cada 45 s hasta que cambia o pasan 6 min.
fn watch_mmr(app: &AppHandle) {
  let (mut last_poll, mut last_mmr, mut settled) = (0, String::new(), 0);
  loop {
    std::thread::sleep(Duration::from_secs(5));
    keep_overlay_alive(app);
    let recorder = app.state::<Recorder>();
    let Some((start, end)) = recorder.unattended_match() else { continue };
    let now = now_ms();
    let after_match = end > settled && now < end + 6 * 60_000 && now >= last_poll + 45_000;
    let new_match = start > last_poll;
    if !(new_match || after_match) {
      continue;
    }
    let Some(source) = app.state::<AppState>().mmr_source.lock().unwrap().clone() else { continue };
    last_poll = now;
    match fetch_mmr(&source) {
      Some(mmr) if mmr != last_mmr => {
        recorder.push(mmr.clone());
        last_mmr = mmr;
        settled = end;
      }
      Some(_) => {}
      None => settled = end, // error o bloqueo: no se insiste hasta la próxima partida
    }
  }
}

// Con la ventana minimizada, WebView2 deja de pintar y suelta la memoria que puede.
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

// La ventana se crea al abrirla y se destruye al cerrarla: WebView2 son más de 100 MB, y
// en la bandeja no hace falta (graba recorder.rs).
// En su propio hilo: en Windows, crear una ventana desde un evento se bloquea.
// De una en una: crearla tarda, y pedirla dos veces abriría dos, cada una con su historial.
static OPENING: Mutex<()> = Mutex::new(());
fn open_main(app: &AppHandle, visible: bool) {
  let app = app.clone();
  std::thread::spawn(move || {
    app.state::<AppState>().boot_hidden.store(!visible, Relaxed);
    let _turn = OPENING.lock();
    let window = app.get_webview_window("main").or_else(|| {
      let config = app.config().app.windows.first()?;
      // Sin foco al crearla: oculta también se lo quitaría al juego. Si es visible lo pide abajo.
      let builder = WebviewWindowBuilder::from_config(&app, config).ok()?.focused(false);
      // Una página nueva (recarga, modo demo) no hereda el canal de la anterior.
      builder.on_page_load(|window, payload| if payload.event() == PageLoadEvent::Started { detach(window.app_handle()) }).build().ok()
    });
    if let Some(window) = window && visible {
      set_webview_awake(&window, true);
      let _ = window.show();
      let _ = window.unminimize();
      let _ = window.set_focus();
    }
  });
}

// La página que recibía los mensajes y pintaba el overlay ya no está.
fn detach(app: &AppHandle) {
  app.state::<Recorder>().detach();
  app.state::<Overlay>().keep(vec![]);
}

// Lo que sale en el overlay lo decide y lo dibuja el front, así que con el juego abierto hace
// falta la ventana aunque no se vea. Con el juego cerrado se destruye, como siempre.
fn overlay_needs_window(app: &AppHandle) -> bool {
  app.state::<AppState>().overlay.load(Relaxed) && app.state::<Recorder>().connected()
}

fn keep_overlay_alive(app: &AppHandle) {
  if app.state::<AppState>().boot_hidden.load(Relaxed) {
    return; // aún está leyendo los ajustes
  }
  match (app.get_webview_window("main"), overlay_needs_window(app)) {
    (None, true) => open_main(app, false),
    (Some(window), false) if !window.is_visible().unwrap_or(true) => close_main(app),
    _ => {}
  }
}

fn close_main(app: &AppHandle) {
  app.state::<AppState>().minimized.store(false, Relaxed);
  if overlay_needs_window(app) {
    if let Some(window) = app.get_webview_window("main") {
      let _ = window.hide();
      set_webview_awake(&window, false);
    }
    return;
  }
  detach(app);
  if let Some(window) = app.get_webview_window("main") {
    let _ = window.destroy();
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
    .plugin(tauri_plugin_single_instance::init(|app, _, _| open_main(app, true)))
    .plugin(tauri_plugin_window_state::Builder::default().with_state_flags(WINDOW_STATE).build())
    .plugin(tauri_plugin_http::init())
    .plugin(tauri_plugin_opener::init())
    .plugin(tauri_plugin_updater::Builder::new().build())
    .plugin(tauri_plugin_autostart::Builder::new().arg("--minimized").build())
    .manage(Recorder::new())
    .manage(AppState { close_to_tray: AtomicBool::new(true), minimized: AtomicBool::new(false), boot_hidden: AtomicBool::new(false), mmr_source: Mutex::new(None), overlay: AtomicBool::new(false) })
    .manage(Overlay::default())
    .setup(|app| {
      let open = MenuItem::with_id(app, "open", "Open", true, None::<&str>)?;
      let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
      TrayIconBuilder::new()
        .icon(tauri::include_image!("icons/tray.png"))
        .tooltip("RL Match Pulse")
        .menu(&Menu::with_items(app, &[&open, &quit])?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| if event.id() == "quit" { app.exit(0) } else { open_main(app, true) })
        .on_tray_icon_event(|tray, event| {
          if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
            open_main(tray.app_handle(), true);
          }
        })
        .build(app)?;
      app.manage(TrayMenu { open, quit });
      if let Ok(file) = data_file(app.handle(), "pending.json") {
        app.state::<Recorder>().restore(file);
      }
      let handle = app.handle().clone();
      std::thread::spawn(move || handle.state::<Recorder>().run());
      let handle = app.handle().clone();
      std::thread::spawn(move || watch_mmr(&handle));
      let handle = app.handle().clone();
      std::thread::spawn(move || handle.state::<Overlay>().run(&handle));
      open_main(app.handle(), !std::env::args().any(|a| a == "--minimized"));
      Ok(())
    })
    .on_window_event(|window, event| {
      let app = window.app_handle();
      let state = app.state::<AppState>();
      match event {
        WindowEvent::CloseRequested { api, .. } if state.close_to_tray.load(Relaxed) => {
          api.prevent_close();
          let _ = app.save_window_state(WINDOW_STATE);
          close_main(app);
        }
        // Minimizar y restaurar llegan como cambio de tamaño.
        WindowEvent::Resized(_) => {
          let minimized = window.is_minimized().unwrap_or(false);
          if state.minimized.swap(minimized, Relaxed) != minimized && let Some(webview) = app.get_webview_window("main") {
            set_webview_awake(&webview, !minimized);
          }
        }
        _ => {}
      }
    })
    .invoke_handler(tauri::generate_handler![set_prefs, attach, confirm, sessions_load, sessions_save, backup_save, update_install, tracker_fetch, overlay_paint, overlay_keep, overlay_game, overlay_key_free])
    .build(tauri::generate_context!())
    .expect("error while building tauri application")
    .run(|app, event| {
      // Quedarse sin ventanas no es salir, si tiene que seguir en la bandeja.
      if let RunEvent::ExitRequested { code: None, api, .. } = event && app.state::<AppState>().close_to_tray.load(Relaxed) {
        api.prevent_exit();
      }
    });
}
