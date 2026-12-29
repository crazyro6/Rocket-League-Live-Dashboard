// El overlay: una ventanita nativa por elemento, encima del juego y sin tocarlo. Cada una es
// una imagen fija que Windows guarda: aquí solo se cambia cuando el front (src/overlay.js)
// manda otra, así que quieta no gasta nada. Transparente, no recibe clics ni quita el foco.
// Los atajos solo están registrados con el juego delante, para no quitárselos a nadie.
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::ptr::{null, null_mut};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use tauri::{AppHandle, Emitter};
use windows_sys::Win32::Foundation::{HWND, POINT, RECT, SIZE};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, Deserialize, PartialEq)]
pub struct Key {
  modifiers: u32,
  vk: u32,
}

#[derive(Clone, Copy, PartialEq, Serialize)]
pub struct Size {
  w: i32,
  h: i32,
}

// `x` e `y` van de 0 a 1: 0 pega el elemento a un borde del juego y 1 al otro.
pub struct Paint {
  id: String,
  x: f32,
  y: f32,
  w: i32,
  h: i32,
  pixels: Vec<u8>,
}

impl Paint {
  // `spec` = "id,x,y,ancho". Los píxeles llegan como los da un canvas (RGBA) y salen como
  // los quiere Windows: BGRA con el color ya multiplicado por su opacidad.
  pub fn new(spec: &str, rgba: &[u8]) -> Option<Self> {
    let mut parts = spec.split(',');
    let id = parts.next()?.to_string();
    let (x, y): (f32, f32) = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
    let w: usize = parts.next()?.parse().ok()?;
    if !(1..=8192).contains(&w) || rgba.is_empty() || rgba.len() % (w * 4) != 0 || !x.is_finite() || !y.is_finite() {
      return None;
    }
    let h = i32::try_from(rgba.len() / (w * 4)).ok().filter(|h| *h <= 8192)?;
    let mut pixels = Vec::with_capacity(rgba.len());
    for p in rgba.chunks_exact(4) {
      let mul = |c: u8| ((c as u32 * p[3] as u32 + 127) / 255) as u8;
      pixels.extend([mul(p[2]), mul(p[1]), mul(p[0]), p[3]]);
    }
    Some(Self { id, x: x.clamp(0.0, 1.0), y: y.clamp(0.0, 1.0), w: w as i32, h, pixels })
  }
}

enum Cmd {
  Keys(Option<[Key; 2]>),
  Paint(Paint),
  Keep(Vec<String>),
}

#[derive(Default)]
pub struct Overlay {
  queue: Mutex<Vec<Cmd>>,
  thread: AtomicU32,
  // Tamaño del juego si está delante.
  game: Mutex<Option<Size>>,
}

impl Overlay {
  fn send(&self, cmd: Cmd) {
    self.queue.lock().unwrap().push(cmd);
    unsafe { PostThreadMessageW(self.thread.load(Relaxed), WM_APP, 0, 0) };
  }
  // None = overlay apagado.
  pub fn set_keys(&self, keys: Option<[Key; 2]>) {
    self.send(Cmd::Keys(keys));
  }
  pub fn paint(&self, paint: Paint) {
    self.send(Cmd::Paint(paint));
  }
  // Quita los elementos que no estén en la lista.
  pub fn keep(&self, ids: Vec<String>) {
    self.send(Cmd::Keep(ids));
  }
  pub fn game(&self) -> Option<Size> {
    *self.game.lock().unwrap()
  }

  // Para su propio hilo: las ventanas y los atajos son del hilo que los crea.
  pub fn run(&self, app: &AppHandle) {
    let mut windows = Windows::default();
    let mut keys: Option<[Key; 2]> = None;
    let mut watch: Option<(HWINEVENTHOOK, usize)> = None;
    let mut msg = MSG::default();
    unsafe {
      PeekMessageW(&mut msg, null_mut(), WM_USER, WM_USER, PM_NOREMOVE); // crea la cola de mensajes
      self.thread.store(GetCurrentThreadId(), Relaxed);
      PostThreadMessageW(GetCurrentThreadId(), WM_APP, 0, 0); // por si algo llegó antes
      while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
        match msg.message {
          WM_HOTKEY => {
            let _ = app.emit("overlay-key", msg.wParam);
            continue;
          }
          WM_APP | WM_TIMER => {}
          _ => {
            DispatchMessageW(&msg);
            continue;
          }
        }
        for cmd in std::mem::take(&mut *self.queue.lock().unwrap()) {
          match cmd {
            Cmd::Keys(next) => {
              if next != keys && windows.game.is_some() {
                set_hotkeys(keys, false);
                set_hotkeys(next, true);
              }
              keys = next;
              match (keys, watch) {
                (Some(_), None) => {
                  let hook = SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, null_mut(), Some(on_foreground), 0, 0, WINEVENT_OUTOFCONTEXT);
                  // Lo del reloj es para los cambios de resolución, que no avisan.
                  watch = Some((hook, SetTimer(null_mut(), 0, 1000, None)));
                }
                (None, Some((hook, timer))) => {
                  UnhookWinEvent(hook);
                  KillTimer(null_mut(), timer);
                  watch = None;
                }
                _ => {}
              }
            }
            Cmd::Paint(paint) => windows.paint(paint),
            Cmd::Keep(ids) => windows.keep(&ids),
          }
        }
        let game = keys.and_then(|_| game_rect());
        if !same(&game, &windows.game) {
          if game.is_some() != windows.game.is_some() {
            set_hotkeys(keys, game.is_some());
          }
          windows.set_game(game);
          let size = game.map(|r| Size { w: r.right - r.left, h: r.bottom - r.top });
          *self.game.lock().unwrap() = size;
          let _ = app.emit("overlay-game", size);
        }
      }
    }
  }
}

fn same(a: &Option<RECT>, b: &Option<RECT>) -> bool {
  let key = |r: &RECT| (r.left, r.top, r.right, r.bottom);
  a.as_ref().map(key) == b.as_ref().map(key)
}

unsafe extern "system" fn on_foreground(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
  unsafe { PostThreadMessageW(GetCurrentThreadId(), WM_APP, 0, 0) };
}

fn set_hotkeys(keys: Option<[Key; 2]>, on: bool) {
  for (id, key) in keys.iter().flatten().enumerate() {
    unsafe {
      if on {
        RegisterHotKey(null_mut(), id as i32, key.modifiers | MOD_NOREPEAT, key.vk);
      } else {
        UnregisterHotKey(null_mut(), id as i32);
      }
    }
  }
}

// ¿La puede usar la app, o ya es de otro programa?
pub fn key_is_free(key: Key) -> bool {
  const TEST: i32 = 0x1000;
  unsafe {
    let free = RegisterHotKey(null_mut(), TEST, key.modifiers | MOD_NOREPEAT, key.vk) != 0;
    if free {
      UnregisterHotKey(null_mut(), TEST);
    }
    free
  }
}

// Dónde está el juego en la pantalla, si es la ventana activa. Se reconoce por su ventana,
// sin abrir su proceso: con el anticheat, cuanto menos se le toque, mejor.
fn game_rect() -> Option<RECT> {
  unsafe {
    let hwnd = GetForegroundWindow();
    let mut text = [0u16; 64];
    let n = GetClassNameW(hwnd, text.as_mut_ptr(), 64);
    if String::from_utf16_lossy(&text[..n.max(0) as usize]) != "LaunchUnrealUWindowsClient" {
      return None;
    }
    let n = GetWindowTextW(hwnd, text.as_mut_ptr(), 64);
    if !String::from_utf16_lossy(&text[..n.max(0) as usize]).starts_with("Rocket League") {
      return None;
    }
    let (mut rect, mut origin) = (RECT::default(), POINT::default());
    if GetClientRect(hwnd, &mut rect) == 0 || ClientToScreen(hwnd, &mut origin) == 0 || rect.right == 0 {
      return None;
    }
    Some(RECT { left: origin.x, top: origin.y, right: origin.x + rect.right, bottom: origin.y + rect.bottom })
  }
}

struct Window {
  hwnd: HWND,
  x: f32,
  y: f32,
  w: i32,
  h: i32,
}

#[derive(Default)]
struct Windows {
  list: HashMap<String, Window>,
  game: Option<RECT>,
}

impl Windows {
  fn position(game: &RECT, w: &Window) -> POINT {
    let at = |from: i32, to: i32, size: i32, k: f32| from + ((to - from - size) as f32 * k).round() as i32;
    POINT { x: at(game.left, game.right, w.w, w.x), y: at(game.top, game.bottom, w.h, w.y) }
  }

  fn show(&self, w: &Window) {
    unsafe {
      match &self.game {
        Some(game) => {
          let p = Self::position(game, w);
          SetWindowPos(w.hwnd, HWND_TOPMOST, p.x, p.y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
        None => {
          ShowWindow(w.hwnd, SW_HIDE);
        }
      }
    }
  }

  fn set_game(&mut self, game: Option<RECT>) {
    self.game = game;
    self.list.values().for_each(|w| self.show(w));
  }

  fn keep(&mut self, ids: &[String]) {
    self.list.retain(|id, w| {
      let stays = ids.contains(id);
      if !stays {
        unsafe { DestroyWindow(w.hwnd) };
      }
      stays
    });
  }

  fn paint(&mut self, paint: Paint) {
    unsafe {
      let hwnd = self.list.get(&paint.id).map_or_else(create_window, |w| w.hwnd);
      if hwnd.is_null() {
        return;
      }
      let window = Window { hwnd, x: paint.x, y: paint.y, w: paint.w, h: paint.h };
      let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
          biSize: size_of::<BITMAPINFOHEADER>() as u32,
          biWidth: paint.w,
          biHeight: -paint.h, // de arriba abajo
          biPlanes: 1,
          biBitCount: 32,
          biCompression: BI_RGB,
          ..Default::default()
        },
        ..Default::default()
      };
      let dc = CreateCompatibleDC(null_mut());
      let mut bits = null_mut();
      let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
      if !bitmap.is_null() && !bits.is_null() {
        std::ptr::copy_nonoverlapping(paint.pixels.as_ptr(), bits.cast(), paint.pixels.len());
        let old = SelectObject(dc, bitmap);
        let at = self.game.as_ref().map(|game| Self::position(game, &window));
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        UpdateLayeredWindow(hwnd, null_mut(), at.as_ref().map_or(null(), |p| p), &SIZE { cx: paint.w, cy: paint.h }, dc, &POINT::default(), 0, &blend, ULW_ALPHA);
        SelectObject(dc, old);
      }
      DeleteObject(bitmap);
      DeleteDC(dc);
      self.show(&window);
      self.list.insert(paint.id, window);
    }
  }
}

// De la clase STATIC, que ya existe: solo hace falta un sitio donde poner la imagen.
fn create_window() -> HWND {
  let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
  let style = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
  unsafe { CreateWindowExW(style, class.as_ptr(), null(), WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), null_mut(), null()) }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn canvas_pixels_become_what_windows_wants() {
    let p = Paint::new("a1,0,1.5,2", &[255, 100, 0, 255, 200, 100, 50, 128]).unwrap();
    assert_eq!((p.id.as_str(), p.x, p.y, p.w, p.h), ("a1", 0.0, 1.0, 2, 1));
    assert_eq!(p.pixels, [0, 100, 255, 255, 25, 50, 100, 128]);
    for bad in ["a,0,0,0", "a,0,0,3", "a,NaN,0,2", "a,0,0", "a,0,0,99999"] {
      assert!(Paint::new(bad, &[0; 8]).is_none(), "{bad}");
    }
    assert!(Paint::new("a,0,0,2", &[]).is_none());
  }

  #[test]
  fn elements_stick_to_the_edges_of_the_game() {
    let game = RECT { left: 100, top: 50, right: 2020, bottom: 1130 };
    let at = |x, y| {
      let p = Windows::position(&game, &Window { hwnd: null_mut(), x, y, w: 300, h: 80 });
      (p.x, p.y)
    };
    assert_eq!(at(0.0, 0.0), (100, 50));
    assert_eq!(at(1.0, 1.0), (1720, 1050));
    assert_eq!(at(0.5, 0.5), (910, 550));
  }
}
