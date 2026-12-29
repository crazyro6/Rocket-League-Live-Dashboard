// Lo que el navegador no puede: llevar la partida y la sesión haya ventana o no (live.rs),
// pedir los rangos (ranks.rs), pintar el overlay y vivir en la bandeja del sistema.
mod live;
mod overlay;
mod ranks;

use live::{Live, Old};
use overlay::Overlay;
use ranks::Ranks;
use rl_core::demo::{Answer, Demo, Request};
use rl_core::{Action, Patch};
use serde::Deserialize;
use serde_json::Value;
use std::path::PathBuf;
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
  prime_token: Mutex<String>,
  demo: Mutex<Option<Demo>>,
  overlay: AtomicBool,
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
  port: u16,
  close_to_tray: bool,
  always_on_top: bool,
  tray_open: String,
  tray_quit: String,
  prime_token: String, // vacío = no hay
  // Los atajos del overlay (pequeño y completo), o nada si está apagado.
  overlay: Option<[overlay::Key; 2]>,
}

#[tauri::command]
fn set_prefs(window: WebviewWindow, state: State<'_, AppState>, live: State<'_, Live>, overlay: State<'_, Overlay>, menu: State<'_, TrayMenu>, prefs: Prefs) {
  state.overlay.store(prefs.overlay.is_some(), Relaxed);
  overlay.set_keys(prefs.overlay);
  live.interval_ms.store(prefs.interval_ms, Relaxed);
  live.port.store(prefs.port, Relaxed);
  state.close_to_tray.store(prefs.close_to_tray, Relaxed);
  *state.prime_token.lock().unwrap() = prefs.prime_token;
  let _ = window.set_always_on_top(prefs.always_on_top);
  let _ = menu.open.set_text(prefs.tray_open);
  let _ = menu.quit.set_text(prefs.tray_quit);
  if state.boot_hidden.swap(false, Relaxed) {
    close_main(window.app_handle());
  }
}

// La ventana pide cómo va todo y, desde ahí, lo que vaya cambiando. old: lo que guardaba ella
// hasta la 0.6.0.
#[tauri::command]
fn attach(live: State<'_, Live>, on_patch: Channel<Patch>, old: Option<Old>) {
  live.attach(on_patch, old);
}

// Lo que se hace desde la ventana: sesión nueva, borrar, copia de seguridad…
#[tauri::command(async)]
fn act(live: State<'_, Live>, action: Action) -> Result<Value, String> {
  live.act(action)
}

#[tauri::command]
fn demo(state: State<'_, AppState>, request: Request, now: i64) -> Result<Answer, String> {
  Demo::call(&mut state.demo.lock().unwrap(), request, now)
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

// La copia de seguridad va a Descargas. Devuelve la ruta.
#[tauri::command]
fn backup_save(app: AppHandle, name: String, text: String) -> Result<PathBuf, String> {
  if !name.ends_with(".json") || name.contains(['/', '\\', ':']) {
    return Err("invalid name".into());
  }
  let file = app.path().download_dir().map_err(|e| e.to_string())?.join(name);
  live::write_file(&file, &text).map_err(|e| e.to_string())?;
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
// en la bandeja no hace falta (la partida la lleva live.rs).
// En su propio hilo: en Windows, crear una ventana desde un evento se bloquea.
// De una en una: crearla tarda, y pedirla dos veces abriría dos, y sobraría una.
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
  app.state::<Live>().detach();
  app.state::<Overlay>().keep(vec![]);
}

// Lo que sale en el overlay lo decide y lo dibuja el front, así que con el juego abierto hace
// falta la ventana aunque no se vea. Con el juego cerrado se destruye, como siempre.
fn overlay_needs_window(app: &AppHandle) -> bool {
  app.state::<AppState>().overlay.load(Relaxed) && app.state::<Live>().connected()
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
    .plugin(tauri_plugin_opener::init())
    .plugin(tauri_plugin_updater::Builder::new().build())
    .plugin(tauri_plugin_autostart::Builder::new().arg("--minimized").build())
    .manage(AppState { close_to_tray: AtomicBool::new(true), minimized: AtomicBool::new(false), boot_hidden: AtomicBool::new(false), prime_token: Mutex::default(), demo: Mutex::default(), overlay: AtomicBool::new(false) })
    .manage(Overlay::default())
    .manage(Ranks::new())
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
      let dir = app.path().app_data_dir()?;
      std::fs::create_dir_all(&dir)?;
      app.manage(Live::new(dir));
      let in_background = |run: fn(&AppHandle)| {
        let app = app.handle().clone();
        std::thread::spawn(move || run(&app));
      };
      in_background(|app| app.state::<Live>().run());
      in_background(|app| app.state::<Live>().look_up(&app.state::<Ranks>(), || app.state::<AppState>().prime_token.lock().unwrap().clone()));
      in_background(|app| app.state::<Overlay>().run(app));
      in_background(|app| loop {
        std::thread::sleep(Duration::from_secs(5));
        keep_overlay_alive(app);
      });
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
    .invoke_handler(tauri::generate_handler![set_prefs, attach, act, demo, backup_save, update_install, ranks::rank_profile, ranks::rank_token_check, overlay_paint, overlay_keep, overlay_game, overlay_key_free])
    .build(tauri::generate_context!())
    .expect("error while building tauri application")
    .run(|app, event| {
      // Quedarse sin ventanas no es salir, si tiene que seguir en la bandeja.
      if let RunEvent::ExitRequested { code: None, api, .. } = event && app.state::<AppState>().close_to_tray.load(Relaxed) {
        api.prevent_exit();
      }
    });
}
