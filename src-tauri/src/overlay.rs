// El overlay: una ventanita nativa por elemento, encima del juego y sin tocarlo. Cada una es
// una imagen fija que Windows guarda: solo se pinta otra (draw.rs) cuando cambia lo que enseña
// (core/src/overlay.rs), así que quieta no gasta nada. Transparente, no recibe clics ni quita el foco.
// Los atajos solo están registrados con el juego delante, para no quitárselos a nadie.
use crate::draw::{Icons, Image, Painter};
use rl_core::overlay::{Element, Key};
use std::ptr::{null, null_mut};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;
use windows_sys::Win32::Foundation::{HWND, POINT, RECT, SIZE};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

enum Cmd {
  Keys(Option<[Key; 2]>),
  Show(Vec<Element>),
  // Uno suelto, para los ajustes: el elemento, píxeles por unidad y a quién contestar.
  Draw(Element, f32, Sender<Image>),
}

#[derive(Default)]
pub struct Overlay {
  queue: Mutex<Vec<Cmd>>,
  thread: AtomicU32,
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
  // Todo lo que tiene que verse; lo que no esté, se quita.
  pub fn show(&self, elements: Vec<Element>) {
    self.send(Cmd::Show(elements));
  }
  pub fn draw(&self, element: Element, k: f32) -> Option<Image> {
    let (reply, image) = channel();
    self.send(Cmd::Draw(element, k, reply));
    image.recv_timeout(Duration::from_secs(5)).ok()
  }

  // Para su propio hilo: las ventanas y los atajos son del hilo que los crea. on_key: se ha
  // pulsado el atajo del pequeño (0) o del completo (1).
  pub fn run(&self, icons: Icons, on_key: impl Fn(usize)) {
    let mut painter = None;
    let mut wanted: Vec<Element> = vec![];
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
            on_key(msg.wParam);
            continue;
          }
          WM_APP | WM_TIMER => {}
          _ => {
            DispatchMessageW(&msg);
            continue;
          }
        }
        let cmds = std::mem::take(&mut *self.queue.lock().unwrap());
        for cmd in cmds {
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
            Cmd::Show(elements) => wanted = elements,
            Cmd::Draw(element, k, reply) => {
              if let Some(image) = paint(&mut painter, &icons, &element, k) {
                let _ = reply.send(image);
              }
            }
          }
        }
        let game = keys.and_then(|_| game_rect());
        if !same(&game, &windows.game) {
          if game.is_some() != windows.game.is_some() {
            set_hotkeys(keys, game.is_some());
          }
          windows.set_game(game);
          if game.is_none() {
            painter = None; // unos 8 MB
          }
        }
        windows.update(&wanted, |element, k| paint(&mut painter, &icons, element, k));
      }
    }
  }
}

// Lo que necesita para pintar se prepara la primera vez que hace falta.
fn paint(painter: &mut Option<Painter>, icons: &Icons, element: &Element, k: f32) -> Option<Image> {
  if painter.is_none() {
    *painter = Painter::new(icons.clone()).inspect_err(|e| eprintln!("overlay: {e}")).ok();
  }
  painter.as_ref()?.paint(element, k).inspect_err(|e| eprintln!("overlay: {e}")).ok()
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
  w: i32,
  h: i32,
  // Lo que enseña, y para qué altura del juego se pintó.
  shows: Option<(Element, i32)>,
}

impl Drop for Window {
  fn drop(&mut self) {
    unsafe { DestroyWindow(self.hwnd) };
  }
}

#[derive(Default)]
struct Windows {
  list: Vec<(String, Window)>,
  game: Option<RECT>,
}

// Dónde cae en el juego un elemento de `size` píxeles; x e y, de 0 a 1.
fn position(game: &RECT, size: (i32, i32), x: f32, y: f32) -> POINT {
  let at = |from: i32, to: i32, size: i32, k: f32| from + ((to - from - size) as f32 * k.clamp(0.0, 1.0)).round() as i32;
  POINT { x: at(game.left, game.right, size.0, x), y: at(game.top, game.bottom, size.1, y) }
}

impl Windows {
  fn set_game(&mut self, game: Option<RECT>) {
    self.game = game;
    self.list.iter().for_each(|(_, w)| self.show(w));
  }

  fn show(&self, w: &Window) {
    unsafe {
      match (&self.game, &w.shows) {
        (Some(game), Some((element, _))) => {
          let p = position(game, (w.w, w.h), element.x, element.y);
          SetWindowPos(w.hwnd, HWND_TOPMOST, p.x, p.y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
        _ => {
          ShowWindow(w.hwnd, SW_HIDE);
        }
      }
    }
  }

  // Sin el juego delante no se ve nada, así que tampoco se pinta.
  fn update(&mut self, wanted: &[Element], mut paint: impl FnMut(&Element, f32) -> Option<Image>) {
    self.list.retain(|(id, _)| wanted.iter().any(|e| e.id == *id));
    let Some(game) = self.game else { return };
    let height = game.bottom - game.top;
    for element in wanted {
      let n = self.list.iter().position(|(id, _)| *id == element.id).unwrap_or_else(|| {
        self.list.push((element.id.clone(), Window { hwnd: create_window(), w: 1, h: 1, shows: None }));
        self.list.len() - 1
      });
      let window = &mut self.list[n].1;
      if window.shows.as_ref().is_some_and(|(shown, h)| shown == element && *h == height) {
        continue;
      }
      if let Some(image) = paint(element, element.size * height as f32 / 1080.0) {
        window.set_image(&image, position(&game, (image.w as i32, image.h as i32), element.x, element.y));
      }
      // También si ha fallado: no se intenta otra vez hasta que cambie.
      window.shows = Some((element.clone(), height));
      self.show(&self.list[n].1);
    }
  }
}

impl Window {
  fn set_image(&mut self, image: &Image, at: POINT) {
    (self.w, self.h) = (image.w as i32, image.h as i32);
    let info = BITMAPINFO {
      bmiHeader: BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: self.w,
        biHeight: -self.h, // de arriba abajo
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB,
        ..Default::default()
      },
      ..Default::default()
    };
    unsafe {
      let dc = CreateCompatibleDC(null_mut());
      let mut bits = null_mut();
      let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
      if !bitmap.is_null() && !bits.is_null() {
        std::ptr::copy_nonoverlapping(image.pixels.as_ptr(), bits.cast(), image.pixels.len());
        let old = SelectObject(dc, bitmap);
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        UpdateLayeredWindow(self.hwnd, null_mut(), &at, &SIZE { cx: self.w, cy: self.h }, dc, &POINT::default(), 0, &blend, ULW_ALPHA);
        SelectObject(dc, old);
      }
      DeleteObject(bitmap);
      DeleteDC(dc);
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
  fn elements_stick_to_the_edges_of_the_game() {
    let game = RECT { left: 100, top: 50, right: 2020, bottom: 1130 };
    let at = |x, y| {
      let p = position(&game, (300, 80), x, y);
      (p.x, p.y)
    };
    assert_eq!(at(0.0, 0.0), (100, 50));
    assert_eq!(at(1.0, 1.0), (1720, 1050));
    assert_eq!(at(0.5, 0.5), (910, 550));
    assert_eq!(at(-3.0, 7.0), (100, 1050));
  }
}
