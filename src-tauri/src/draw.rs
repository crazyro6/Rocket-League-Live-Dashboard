// Pinta un elemento del overlay con Direct2D, sin tocar la GPU: el resultado es una imagen fija.
// Dónde va cada cosa lo dice core (layout.rs).
use rl_core::layout::{Align, BACKGROUND, Color, Family, Font, Measure, RADIUS, Shape};
use rl_core::overlay::Element;
use std::cell::RefCell;
use std::collections::HashMap;
use std::ptr::null;
use std::rc::Rc;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
use windows::core::{Result, w};
use windows_numerics::{Matrix3x2, Vector2};

const MAX_SIDE: f32 = 8192.0;
const MAX_ICONS: usize = 32;
// Del centro de la línea a la línea base, en cuerpos de letra.
const MIDDLE: f32 = 0.3;

// Como lo quiere Windows: BGRA, con el color ya multiplicado por su opacidad.
pub struct Image {
  pub w: usize,
  pub h: usize,
  pub pixels: Vec<u8>,
}

impl Image {
  // Como lo quiere un canvas: RGBA, sin multiplicar.
  pub fn to_rgba(&self) -> Vec<u8> {
    let color = |c: u8, a: u8| if a == 0 { 0 } else { ((c as u32 * 255 + a as u32 / 2) / a as u32).min(255) as u8 };
    self.pixels.chunks_exact(4).flat_map(|p| [color(p[2], p[3]), color(p[1], p[3]), color(p[0], p[3]), p[3]]).collect()
  }
}

// El PNG de un rango (public/ranks/).
pub type Icons = Rc<dyn Fn(u8) -> Option<Vec<u8>>>;

pub struct Painter {
  d2d: ID2D1Factory,
  dwrite: IDWriteFactory,
  wic: IWICImagingFactory,
  round: ID2D1StrokeStyle,
  formats: RefCell<HashMap<Font, IDWriteTextFormat>>,
  icon_png: Icons,
  icons: RefCell<HashMap<(u8, u32), IWICBitmapSource>>, // por rango y tamaño en píxeles
}

impl Measure for Painter {
  fn width(&self, text: &str, font: Font) -> f32 {
    self.text(text, font).map_or(0.0, |(_, width, _)| width)
  }
}

impl Painter {
  pub fn new(icon_png: Icons) -> Result<Self> {
    unsafe {
      let _ = CoInitializeEx(None, COINIT_MULTITHREADED); // si ya lo estaba, vale igual
      let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
      let round = d2d.CreateStrokeStyle(&D2D1_STROKE_STYLE_PROPERTIES { lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 1.0, ..Default::default() }, None)?;
      Ok(Self {
        d2d,
        dwrite: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?,
        wic: CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?,
        round,
        formats: RefCell::default(),
        icon_png,
        icons: RefCell::default(),
      })
    }
  }

  // k: píxeles por unidad.
  pub fn paint(&self, element: &Element, k: f32) -> Result<Image> {
    let drawing = element.model.layout(self);
    let side = |n: f32| (n * k).ceil().clamp(1.0, MAX_SIDE) as u32;
    let (w, h) = (side(drawing.w), side(drawing.h));
    let bg = element.bg.clamp(0.0, 1.0);
    let back = (bg > 0.0).then_some((drawing.w, drawing.h, bg));
    if bg >= 0.5 {
      return self.render(w, h, k, back, &drawing.shapes);
    }
    // Con poco fondo, el texto necesita su propia sombra para leerse sobre el campo.
    let front = self.render(w, h, k, None, &drawing.shapes)?;
    let mut image = self.render(w, h, k, back, &[])?;
    add_shadow(&mut image, &front, k);
    Ok(image)
  }

  fn render(&self, w: u32, h: u32, k: f32, back: Option<(f32, f32, f32)>, shapes: &[Shape]) -> Result<Image> {
    unsafe {
      let bitmap = self.wic.CreateBitmap(w, h, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad)?;
      let format = D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED };
      let target = self.d2d.CreateWicBitmapRenderTarget(&bitmap, &D2D1_RENDER_TARGET_PROPERTIES { pixelFormat: format, dpiX: 96.0, dpiY: 96.0, ..Default::default() })?;
      target.BeginDraw();
      target.Clear(None);
      target.SetTransform(&Matrix3x2 { M11: k, M22: k, ..Default::default() });
      target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE); // ClearType necesita un fondo opaco
      if let Some((w, h, opacity)) = back {
        fill(&target, (0.0, 0.0, w, h), RADIUS, BACKGROUND, opacity)?;
      }
      let drawn = shapes.iter().try_for_each(|shape| self.shape(&target, shape, k));
      target.EndDraw(None, None)?;
      drawn?;
      let mut pixels = vec![0; (w * h * 4) as usize];
      bitmap.CopyPixels(null(), w * 4, &mut pixels)?;
      Ok(Image { w: w as usize, h: h as usize, pixels })
    }
  }

  unsafe fn shape(&self, target: &ID2D1RenderTarget, shape: &Shape, k: f32) -> Result<()> {
    unsafe {
      match shape {
        Shape::Rect { x, y, w, h, radius, color } => fill(target, (*x, *y, *w, *h), *radius, *color, 1.0)?,
        Shape::Text { text, x, y, font, color, align } => {
          let (layout, width, baseline) = self.text(text, *font)?;
          let left = x - match align {
            Align::Left => 0.0,
            Align::Center => width / 2.0,
            Align::Right => width,
          };
          let origin = Vector2 { X: left, Y: y + font.size as f32 * MIDDLE - baseline };
          target.DrawTextLayout(origin, &layout, &brush(target, *color, 1.0)?, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
        }
        Shape::Icon { rank, x, y, size } => {
          // Ya reducida a su tamaño, y en un píxel entero: si no, se vería borrosa.
          let px = (size * k).round().max(1.0);
          let snap = |n: f32| (n * k).round() / k;
          if let Some(icon) = self.icon(*rank, px as u32) {
            let bitmap = target.CreateBitmapFromWicBitmap(&icon, None)?;
            let (left, top) = (snap(*x), snap(*y));
            let at = D2D_RECT_F { left, top, right: left + px / k, bottom: top + px / k };
            target.DrawBitmap(&bitmap, Some(&at), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
          }
        }
        Shape::Line { points, width, color } => {
          let points: Vec<_> = points.iter().map(|&(x, y)| Vector2 { X: x, Y: y }).collect();
          let path = self.d2d.CreatePathGeometry()?;
          let sink = path.Open()?;
          sink.BeginFigure(points[0], D2D1_FIGURE_BEGIN_HOLLOW);
          sink.AddLines(&points[1..]);
          sink.EndFigure(D2D1_FIGURE_END_OPEN);
          sink.Close()?;
          target.DrawGeometry(&path, &brush(target, *color, 1.0)?, *width, &self.round);
        }
        Shape::Plate { x, y, w, h, cut, radius, mirrored, light, dark } => {
          // As seen with the straight side on the left.
          let at = |from_left: f32, down: f32| Vector2 { X: if *mirrored { x + w - from_left } else { x + from_left }, Y: y + down };
          let corner = |point| D2D1_ARC_SEGMENT {
            point,
            size: D2D_SIZE_F { width: *radius, height: *radius },
            rotationAngle: 0.0,
            sweepDirection: if *mirrored { D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE } else { D2D1_SWEEP_DIRECTION_CLOCKWISE },
            arcSize: D2D1_ARC_SIZE_SMALL,
          };
          let path = self.d2d.CreatePathGeometry()?;
          let sink = path.Open()?;
          sink.BeginFigure(at(*radius, 0.0), D2D1_FIGURE_BEGIN_FILLED);
          sink.AddLines(&[at(*w, 0.0), at(w - cut, *h), at(*radius, *h)]);
          if *radius > 0.0 {
            sink.AddArc(&corner(at(0.0, h - radius)));
            sink.AddLine(at(0.0, *radius));
            sink.AddArc(&corner(at(*radius, 0.0)));
          }
          sink.EndFigure(D2D1_FIGURE_END_CLOSED);
          sink.Close()?;
          let stops = [(0.08, *dark), (1.0, *light)].map(|(position, rgb)| D2D1_GRADIENT_STOP { position, color: color(rgb, 1.0) });
          let stops = target.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?;
          let glow = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES { center: at((w - cut / 2.0) / 2.0, h / 2.0), gradientOriginOffset: Vector2::default(), radiusX: w * 0.72, radiusY: h * 0.72 };
          target.FillGeometry(&path, &target.CreateRadialGradientBrush(&glow, None, &stops)?, None);
        }
      }
      Ok(())
    }
  }

  // El texto colocado, lo que ocupa y a qué altura le queda la línea base.
  fn text(&self, text: &str, font: Font) -> Result<(IDWriteTextLayout, f32, f32)> {
    let text: Vec<u16> = text.encode_utf16().collect();
    unsafe {
      let layout = self.dwrite.CreateTextLayout(&text, &self.format(font)?, f32::MAX, f32::MAX)?;
      let mut size = DWRITE_TEXT_METRICS::default();
      layout.GetMetrics(&mut size)?;
      let mut line = [DWRITE_LINE_METRICS::default()];
      layout.GetLineMetrics(Some(&mut line), &mut 0)?;
      Ok((layout, size.widthIncludingTrailingWhitespace, line[0].baseline))
    }
  }

  fn format(&self, font: Font) -> Result<IDWriteTextFormat> {
    if let Some(format) = self.formats.borrow().get(&font) {
      return Ok(format.clone());
    }
    let family = match font.family {
      Family::Text => w!("Segoe UI"),
      Family::Numbers => w!("Bahnschrift"),
      Family::Emoji => w!("Segoe UI Emoji"),
    };
    let format = unsafe {
      let format = self.dwrite.CreateTextFormat(family, None, DWRITE_FONT_WEIGHT(font.weight as i32), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, font.size as f32, w!(""))?;
      format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
      format
    };
    self.formats.borrow_mut().insert(font, format.clone());
    Ok(format)
  }

  fn icon(&self, rank: u8, px: u32) -> Option<IWICBitmapSource> {
    if let Some(icon) = self.icons.borrow().get(&(rank, px)) {
      return Some(icon.clone());
    }
    let icon = (self.icon_png)(rank).and_then(|png| self.decode(&png, px).inspect_err(|e| eprintln!("rank {rank}: {e}")).ok())?;
    let mut icons = self.icons.borrow_mut();
    if icons.len() >= MAX_ICONS {
      icons.clear(); // al cambiar de tamaño en los ajustes
    }
    icons.insert((rank, px), icon.clone());
    Some(icon)
  }

  fn decode(&self, png: &[u8], px: u32) -> Result<IWICBitmapSource> {
    unsafe {
      let stream = self.wic.CreateStream()?;
      stream.InitializeFromMemory(png)?;
      let frame = self.wic.CreateDecoderFromStream(&stream, null(), WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
      let bgra = WICConvertBitmapSource(&GUID_WICPixelFormat32bppPBGRA, &frame)?;
      let scaler = self.wic.CreateBitmapScaler()?;
      scaler.Initialize(&bgra, px, px, WICBitmapInterpolationModeFant)?;
      // Leída ya entera: `png` no dura.
      Ok(self.wic.CreateBitmapFromSource(&scaler, WICBitmapCacheOnLoad)?.into())
    }
  }
}

fn color(rgb: Color, a: f32) -> D2D1_COLOR_F {
  let part = |shift: u32| (rgb >> shift & 0xff) as f32 / 255.0;
  D2D1_COLOR_F { r: part(16), g: part(8), b: part(0), a }
}

unsafe fn brush(target: &ID2D1RenderTarget, rgb: Color, opacity: f32) -> Result<ID2D1SolidColorBrush> {
  unsafe { target.CreateSolidColorBrush(&color(rgb, opacity), None) }
}

unsafe fn fill(target: &ID2D1RenderTarget, (x, y, w, h): (f32, f32, f32, f32), radius: f32, rgb: Color, opacity: f32) -> Result<()> {
  let rect = D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h };
  let radius = radius.min(w / 2.0).min(h / 2.0);
  unsafe { target.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect, radiusX: radius, radiusY: radius }, &brush(target, rgb, opacity)?) };
  Ok(())
}

// Pone `front` encima de `image`, con una sombra negra desenfocada debajo.
fn add_shadow(image: &mut Image, front: &Image, k: f32) {
  let (w, h) = (front.w, front.h);
  let mut shadow: Vec<f32> = front.pixels.chunks_exact(4).map(|p| p[3] as f32 / 255.0).collect();
  // Tres medias seguidas se parecen mucho a un desenfoque gaussiano (aquí, de 2·k).
  let radius = (2.0 * k).round() as usize;
  let mut line = vec![0.0; w.max(h)];
  for _ in 0..3 {
    for y in 0..h {
      blur(&mut shadow, y * w, 1, w, radius, &mut line);
    }
    for x in 0..w {
      blur(&mut shadow, x, w, h, radius, &mut line);
    }
  }
  let down = k.round() as usize;
  for (i, (out, over)) in image.pixels.chunks_exact_mut(4).zip(front.pixels.chunks_exact(4)).enumerate() {
    let dark = i.checked_sub(down * w).map_or(0.0, |i| shadow[i] * 0.9);
    let rest = 1.0 - over[3] as f32 / 255.0;
    for (n, (out, over)) in out.iter_mut().zip(over).enumerate() {
      let under = *out as f32 * (1.0 - dark) + if n == 3 { dark * 255.0 } else { 0.0 };
      *out = (*over as f32 + under * rest).round().min(255.0) as u8;
    }
  }
}

// La media de cada punto con sus vecinos, en una fila (step 1) o una columna (step = ancho).
fn blur(values: &mut [f32], start: usize, step: usize, len: usize, radius: usize, line: &mut [f32]) {
  for (i, v) in line[..len].iter_mut().enumerate() {
    *v = values[start + i * step];
  }
  let size = (radius * 2 + 1) as f32;
  let mut sum: f32 = line[..len.min(radius)].iter().sum();
  for i in 0..len {
    if i + radius < len {
      sum += line[i + radius];
    }
    values[start + i * step] = sum / size;
    if i >= radius {
      sum -= line[i - radius];
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use rl_core::overlay::Item;
  use rl_core::{Core, History, Saved};
  use serde_json::json;

  fn painter() -> Painter {
    Painter::new(Rc::new(|rank| std::fs::read(format!("../public/ranks/{rank}.png")).ok())).unwrap()
  }

  fn sample(kind: &str, bg: f32) -> Element {
    let fields = ["rank", "mmr", "career", "boost", "net", "record", "streak", "graph", "clock"];
    let item: Item = serde_json::from_value(json!({ "id": "a", "type": kind, "fields": fields, "x": 0, "y": 0, "size": 1, "bg": bg })).unwrap();
    Core::new(Saved::default(), History::load(Ok(None)), 0).overlay_sample(&item).unwrap()
  }

  #[test]
  fn draws_every_element() {
    let painter = painter();
    for kind in ["players", "session", "score", "feed"] {
      let image = painter.paint(&sample(kind, 0.8), 1.5).unwrap();
      assert_eq!(image.pixels.len(), image.w * image.h * 4);
      let at = |x: usize, y: usize| &image.pixels[(y * image.w + x) * 4..][..4];
      assert_eq!(at(0, 0)[3], 0, "{kind}"); // la esquina, redondeada
      assert_eq!(at(image.w / 2, 1)[3], 204, "{kind}"); // el fondo
      assert!(image.pixels.chunks_exact(4).filter(|p| p[3] == 255).count() > 200, "{kind}"); // y algo encima
    }
  }

  #[test]
  fn plates_take_the_color_of_their_team() {
    let image = painter().paint(&sample("score", 0.0), 2.0).unwrap();
    let at = |x: usize, y: usize| &image.pixels[(y * image.w + x) * 4..][..4]; // BGRA
    let (left, right) = (at(4, image.h / 2), at(image.w - 5, image.h / 2));
    assert!(left[0] > left[2] && left[3] == 255, "{left:?}");
    assert!(right[2] > right[0] && right[3] == 255, "{right:?}");
  }

  #[test]
  fn without_a_background_the_text_has_a_shadow() {
    let image = painter().paint(&sample("score", 0.0), 2.0).unwrap();
    let dark = image.pixels.chunks_exact(4).filter(|p| p[3] > 80 && p[..3].iter().all(|c| *c < 20)).count();
    assert!(dark > 200, "{dark}");
    assert!(image.pixels.chunks_exact(4).all(|p| p[..3].iter().all(|c| *c <= p[3])));
  }

  #[test]
  fn a_blur_spreads_without_losing_anything() {
    let mut v = vec![0.0; 9];
    v[4] = 1.0;
    blur(&mut v, 0, 1, 9, 1, &mut [0.0; 9]);
    assert!(v.iter().zip([0., 0., 0., 1., 1., 1., 0., 0., 0.]).all(|(a, b)| (a - b / 3.0).abs() < 1e-6), "{v:?}");
  }

  #[test]
  fn canvas_pixels() {
    let image = Image { w: 3, h: 1, pixels: vec![0, 100, 255, 255, 25, 50, 100, 128, 0, 0, 0, 0] };
    assert_eq!(image.to_rgba(), [255, 100, 0, 255, 199, 100, 50, 128, 0, 0, 0, 0]);
  }
}
