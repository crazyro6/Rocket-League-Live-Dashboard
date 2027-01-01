// Dónde va cada cosa dentro de un elemento del overlay. Las medidas son píxeles en una pantalla
// de 1080 de alto. Cuánto ocupa un texto lo dice quien lo pinta (Measure).
use crate::overlay::{Model, Panel, Row};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Family {
  Text,
  Numbers,
  Emoji,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Font {
  pub family: Family,
  pub weight: u16,
  pub size: u16,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Align {
  Left,
  Center,
  Right,
}

pub type Color = u32; // 0xRRGGBB

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
  Rect { x: f32, y: f32, w: f32, h: f32, radius: f32, color: Color },
  // y: el centro de la línea. x: donde diga align.
  Text { text: String, x: f32, y: f32, font: Font, color: Color, align: Align },
  Icon { rank: u8, x: f32, y: f32, size: f32 },
  Line { points: Vec<(f32, f32)>, width: f32, color: Color },
  // The team's plate, darker in the middle. Its right side is slanted, `cut` pixels shorter at the
  // bottom; `mirrored`, the left one. radius: that of the two corners on the straight side.
  Plate { x: f32, y: f32, w: f32, h: f32, cut: f32, radius: f32, mirrored: bool, light: Color, dark: Color },
}

pub struct Drawing {
  pub w: f32,
  pub h: f32,
  pub shapes: Vec<Shape>,
}

pub trait Measure {
  fn width(&self, text: &str, font: Font) -> f32;
}

pub const BACKGROUND: Color = 0x0b0e14;
pub const RADIUS: f32 = 8.0;
const TEXT: Color = 0xe6e9f0;
const MUTED: Color = 0xa3adbf;
const GOOD: Color = 0x34d399;
const BAD: Color = 0xf87171;
const ACCENT: Color = 0x2dd4bf;
const BOOST: Color = 0xfb923c;
const EMPTY: Color = 0x242c3d;

const PAD: f32 = 12.0;
const MAX_NAME: f32 = 170.0;
const MAX_EVENT: f32 = 300.0;

const fn font(family: Family, weight: u16, size: u16) -> Font {
  Font { family, weight, size }
}
const NAME: Font = font(Family::Text, 600, 15);
const SMALL: Font = font(Family::Text, 400, 12);
const HEAD: Font = font(Family::Text, 400, 11);
const CELL: Font = font(Family::Numbers, 600, 16);

// Light and dark, as in the player cards (App.css).
fn plate_colors(team: i64) -> (Color, Color) {
  if team == 0 { (0x3b82f6, 0x15387c) } else { (0xf0880c, 0x7a3d05) }
}
fn sign_color(n: i64) -> Color {
  match n {
    0 => MUTED,
    n if n > 0 => GOOD,
    _ => BAD,
  }
}
fn largest(values: impl IntoIterator<Item = f32>) -> f32 {
  values.into_iter().fold(0.0, f32::max)
}

struct Pen<'a> {
  measure: &'a dyn Measure,
  shapes: Vec<Shape>,
}

impl Pen<'_> {
  fn width(&self, text: &str, font: Font) -> f32 {
    self.measure.width(text, font)
  }
  fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: Color) {
    self.shapes.push(Shape::Rect { x, y, w, h, radius: 1.5, color });
  }
  fn text(&mut self, text: &str, x: f32, y: f32, font: Font, color: Color, align: Align) {
    self.shapes.push(Shape::Text { text: text.into(), x, y, font, color, align });
  }
  // Si no cabe, se corta con puntos suspensivos.
  fn text_in(&mut self, max: f32, text: &str, x: f32, y: f32, font: Font, color: Color) {
    let mut text = text.to_string();
    if self.width(&text, font) > max {
      while !text.is_empty() && self.width(&format!("{text}…"), font) > max {
        text.pop();
      }
      text.push('…');
    }
    self.text(&text, x, y, font, color, Align::Left);
  }
}

impl Model {
  pub fn layout(&self, measure: &dyn Measure) -> Drawing {
    let mut pen = Pen { measure, shapes: vec![] };
    let (w, h) = match self {
      Model::Players { columns, rows } => players(&mut pen, columns, rows),
      Model::Session(panel) => session(&mut pen, panel),
      Model::Score { blue, orange, clock } => score(&mut pen, &blue.to_string(), &orange.to_string(), clock.as_deref()),
      Model::Feed(rows) => {
        const FONT: Font = font(Family::Text, 400, 14);
        let w = PAD * 2.0 + 26.0 + largest(rows.iter().map(|r| {
          pen.width(&r.text, FONT).min(MAX_EVENT) + if r.detail.is_empty() { 0.0 } else { 12.0 + pen.width(&r.detail, SMALL) }
        }));
        for (i, r) in rows.iter().enumerate() {
          let y = 18.0 + i as f32 * 24.0;
          let color = match r.team {
            Some(0) => 0x7fb0ff,
            Some(1) => 0xffc15c,
            _ => TEXT,
          };
          pen.text(r.icon, PAD, y, font(Family::Emoji, 400, 14), TEXT, Align::Left);
          pen.text_in(MAX_EVENT, &r.text, PAD + 26.0, y, FONT, color);
          pen.text(&r.detail, w - PAD, y, SMALL, MUTED, Align::Right);
        }
        (w, 12.0 + rows.len() as f32 * 24.0)
      }
    };
    Drawing { w, h, shapes: pen.shapes }
  }
}

fn players(pen: &mut Pen, columns: &[String], rows: &[Row]) -> (f32, f32) {
  let icons = rows.iter().any(|r| r.icon.is_some());
  let plate = if icons { 54.0 } else { 16.0 };
  let name_x = plate + 8.0;
  let name_w = largest(rows.iter().map(|r| pen.width(&r.name, NAME).max(pen.width(&r.sub, SMALL)))).min(MAX_NAME);
  let mut end = name_x + name_w;
  let ends: Vec<f32> = columns.iter().enumerate().map(|(i, column)| {
    end += 16.0 + largest(rows.iter().map(|r| pen.width(&r.cells[i], CELL))).max(pen.width(column, HEAD));
    end
  }).collect();
  let head = if columns.len() > 1 { 18.0 } else { 0.0 };
  let row_h = if rows.iter().any(|r| !r.sub.is_empty()) { 42.0 } else { 28.0 };
  if head > 0.0 {
    for (column, x) in columns.iter().zip(&ends) {
      pen.text(column, *x, 6.0 + head / 2.0, HEAD, MUTED, Align::Right);
    }
  }
  let mut y = 6.0 + head;
  for (i, r) in rows.iter().enumerate() {
    if i > 0 && r.team != rows[i - 1].team {
      y += 8.0;
    }
    let mid = y + row_h / 2.0;
    let up = if r.boost.is_some() { 2.0 } else { 0.0 };
    let (light, dark) = plate_colors(r.team);
    let cut = if icons { 8.0 } else { 6.0 };
    pen.shapes.push(Shape::Plate { x: 0.0, y: y + 1.0, w: plate, h: row_h - 2.0, cut, radius: 0.0, mirrored: false, light, dark });
    if let Some(rank) = r.icon {
      pen.shapes.push(Shape::Icon { rank, x: 8.0, y: mid - 17.0, size: 34.0 });
    }
    let name_y = if r.sub.is_empty() { mid - up } else { mid - 9.0 - up };
    pen.text_in(name_w, &r.name, name_x, name_y, NAME, if r.me { ACCENT } else { TEXT });
    if !r.sub.is_empty() {
      pen.text_in(name_w, &r.sub, name_x, mid + 9.0 - up, SMALL, MUTED);
    }
    if let Some(boost) = r.boost {
      pen.rect(name_x, y + row_h - 6.0, name_w, 3.0, EMPTY);
      if boost > 0 {
        pen.rect(name_x, y + row_h - 6.0, name_w * boost as f32 / 100.0, 3.0, BOOST);
      }
    }
    for ((cell, column), x) in r.cells.iter().zip(columns).zip(&ends) {
      let color = if column == "MMR" && !r.mmr_is_old { ACCENT } else if column == "MMR" || cell == "0" { MUTED } else { TEXT };
      pen.text(cell, *x, mid, CELL, color, Align::Right);
    }
    y += row_h;
  }
  (end + PAD, y + 6.0)
}

fn session(pen: &mut Pen, panel: &Panel) -> (f32, f32) {
  const BIG: Font = font(Family::Numbers, 700, 28);
  const MID: Font = font(Family::Numbers, 700, 17);
  const SUB: Font = font(Family::Text, 600, 13);
  let x0 = PAD + if panel.icon.is_some() { 52.0 } else { 0.0 };
  let net = panel.net.map(|n| (if n == 0 { "±0".into() } else { format!("{n:+}") }, n));
  let record = panel.record.map(|r| r.map(|n| n.to_string()));
  let mut top = vec![];
  if let Some(mmr) = &panel.mmr {
    top.push((mmr.as_str(), BIG, if panel.mmr_is_old { MUTED } else { TEXT }));
  }
  if let Some((text, n)) = &net {
    top.push((text, if panel.mmr.is_some() { MID } else { BIG }, sign_color(*n)));
  }
  let mut bottom = vec![];
  if !panel.label.is_empty() {
    bottom.push(vec![(panel.label.as_str(), MUTED)]);
  }
  if let Some([won, lost]) = &record {
    bottom.push(vec![(won, GOOD), ("–", MUTED), (lost, BAD)]);
  }
  if let Some((text, winning)) = &panel.streak {
    bottom.push(vec![(text, if *winning { GOOD } else { BAD })]);
  }
  let line1: f32 = if top.is_empty() { 0.0 } else { 32.0 };
  let line2 = if bottom.is_empty() { 0.0 } else { 20.0 };
  let body = (line1 + line2).max(if panel.icon.is_some() { 44.0 } else { 0.0 });
  let y0 = 8.0 + (body - line1 - line2) / 2.0;
  if let Some(rank) = panel.icon {
    pen.shapes.push(Shape::Icon { rank, x: PAD - 2.0, y: 8.0 + body / 2.0 - 22.0, size: 44.0 });
  }
  let mut end = x0;
  let mut x = x0;
  for (i, (text, font, color)) in top.into_iter().enumerate() {
    pen.text(text, x, y0 + line1 / 2.0 + if i > 0 { 3.0 } else { 0.0 }, font, color, Align::Left);
    end = x + pen.width(text, font);
    x = end + 8.0;
  }
  x = x0;
  for parts in bottom {
    for (text, color) in parts {
      pen.text(text, x, y0 + line1 + line2 / 2.0, SUB, color, Align::Left);
      x += pen.width(text, SUB);
    }
    end = end.max(x);
    x += 12.0;
  }
  let graph = &panel.graph;
  let w = (end + PAD).max(if graph.is_empty() { 0.0 } else { 220.0 });
  if let (Some(min), Some(max), Some(first), Some(last)) = (graph.iter().min(), graph.iter().max(), graph.first(), graph.last()) {
    let step = (w - PAD * 2.0) / (graph.len() - 1).max(1) as f32;
    let range = (max - min).max(1) as f32;
    let points = graph.iter().enumerate().map(|(i, v)| (PAD + i as f32 * step, 8.0 + body + 10.0 + (1.0 - (v - min) as f32 / range) * 32.0)).collect();
    pen.shapes.push(Shape::Line { points, width: 2.0, color: sign_color(last - first) });
  }
  (w, 16.0 + body + if graph.is_empty() { 0.0 } else { 46.0 })
}

fn score(pen: &mut Pen, blue: &str, orange: &str, clock: Option<&str>) -> (f32, f32) {
  const BIG: Font = font(Family::Numbers, 700, 34);
  const CLOCK: Font = font(Family::Numbers, 600, 20);
  let side = largest([24.0, pen.width(blue, BIG), pen.width(orange, BIG)]);
  let mid = clock.map_or(0.0, |clock| pen.width(clock, CLOCK).max(48.0));
  const PLATE: f32 = 26.0;
  let w = (PLATE + 10.0 + side) * 2.0 + mid + 24.0;
  for (team, x) in [(0, 0.0), (1, w - PLATE)] {
    let (light, dark) = plate_colors(team);
    pen.shapes.push(Shape::Plate { x, y: 0.0, w: PLATE, h: 48.0, cut: 9.0, radius: RADIUS, mirrored: team == 1, light, dark });
  }
  pen.text(blue, PLATE + 10.0 + side / 2.0, 25.0, BIG, TEXT, Align::Center);
  pen.text(clock.unwrap_or("–"), w / 2.0, 25.0, CLOCK, if clock.is_some() { TEXT } else { MUTED }, Align::Center);
  pen.text(orange, w - PLATE - 10.0 - side / 2.0, 25.0, BIG, TEXT, Align::Center);
  (w, 48.0)
}
