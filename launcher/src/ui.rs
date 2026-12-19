//! Menu state and drawing. Knows nothing about the hardware, so it runs in tests.
use crate::keys::{Keys, BUTTONS};
use crate::systems::{Game, SYSTEMS};
use fontdue::{Font, FontSettings};
use std::collections::HashMap;

pub struct Canvas { pub w: usize, pub h: usize, pub px: Vec<u32> }

impl Canvas {
    pub fn new(w: usize, h: usize) -> Self { Canvas { w, h, px: vec![0; w * h] } }
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        let (x0, x1) = (x.clamp(0, self.w as i32) as usize, (x + w).clamp(0, self.w as i32) as usize);
        let (y0, y1) = (y.clamp(0, self.h as i32) as usize, (y + h).clamp(0, self.h as i32) as usize);
        for r in y0..y1 { self.px[r * self.w + x0..r * self.w + x1].fill(c); }
    }
    fn blend(&mut self, x: i32, y: i32, c: u32, a: u32) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 || a == 0 { return; }
        let p = &mut self.px[y as usize * self.w + x as usize];
        let mix = |s: u32| (((c >> s) & 255) * a + ((*p >> s) & 255) * (255 - a)) / 255;
        *p = mix(16) << 16 | mix(8) << 8 | mix(0);
    }
}

type Glyph = (fontdue::Metrics, Vec<u8>);
pub struct Text { font: Font, cache: HashMap<(char, u32), Glyph> }

impl Text {
    pub fn new() -> Self {
        let font = Font::from_bytes(include_bytes!("../font.ttf") as &[u8], FontSettings::default()).expect("font");
        Text { font, cache: HashMap::new() }
    }
    pub fn width(&self, s: &str, size: f32) -> i32 {
        s.chars().map(|c| self.font.metrics(c, size).advance_width).sum::<f32>() as i32
    }
    /// Draws text with its baseline at `y`, shortening it to fit `max` pixels.
    pub fn draw(&mut self, cv: &mut Canvas, s: &str, x: i32, y: i32, size: f32, c: u32, max: i32) {
        let mut s = s.to_string();
        if self.width(&s, size) > max {
            while !s.is_empty() && self.width(&s, size) + self.width("…", size) > max { s.pop(); }
            s.push('…');
        }
        let mut pen = x as f32;
        for ch in s.chars() {
            let font = &self.font;
            let (m, bm) = self.cache.entry((ch, size as u32)).or_insert_with(|| font.rasterize(ch, size));
            for (i, a) in bm.iter().enumerate() {
                let (gx, gy) = ((i % m.width) as i32, (i / m.width) as i32);
                cv.blend(pen as i32 + m.xmin + gx, y - m.height as i32 - m.ymin + gy, c, *a as u32);
            }
            pen += m.advance_width;
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Key { Up, Down, PageUp, PageDown, Ok, Back }

#[derive(Debug, PartialEq)]
pub enum Action { None, Play(Game), SetKey(usize), SaveKeys, Rescan, Reboot, PowerOff }

pub struct Section { pub name: String, pub color: u32, pub games: Vec<Game> }

const MENU: [&str; 4] = ["Controls", "Rescan games", "Restart", "Shut down"];

pub struct Ui {
    pub sections: Vec<Section>,
    pub open: Option<usize>,
    sel: usize,
    home_sel: usize,
    controls: bool,
    pub keys: Keys,
    /// The button that is waiting for its new key.
    pub waiting: Option<usize>,
    pub message: Option<String>,
}

impl Ui {
    pub fn new(sections: Vec<Section>, keys: Keys) -> Self {
        Ui { sections, open: None, sel: 0, home_sel: 0, controls: false, keys, waiting: None, message: None }
    }
    fn len(&self) -> usize {
        if self.controls { return BUTTONS.len() + 1; } // the last row restores the standard keys
        match self.open { Some(i) => self.sections[i].games.len(), None => self.sections.len() + MENU.len() }
    }
    pub fn key(&mut self, k: Key) -> Action {
        if self.message.take().is_some() { return Action::None; }
        let n = self.len().max(1);
        match k {
            Key::Up => self.sel = (self.sel + n - 1) % n,
            Key::Down => self.sel = (self.sel + 1) % n,
            Key::PageUp => self.sel = self.sel.saturating_sub(10),
            Key::PageDown => self.sel = (self.sel + 10).min(n - 1),
            Key::Back => if self.open.take().is_some() || std::mem::take(&mut self.controls) { self.sel = self.home_sel },
            Key::Ok if self.controls => {
                if self.sel < BUTTONS.len() { return Action::SetKey(self.sel); }
                self.keys = Keys::default();
                return Action::SaveKeys;
            }
            Key::Ok => match self.open {
                Some(i) => if let Some(g) = self.sections[i].games.get(self.sel) { return Action::Play(g.clone()) },
                None if self.sel < self.sections.len() => {
                    self.home_sel = self.sel;
                    self.open = Some(self.sel);
                    self.sel = 0;
                }
                None => match self.sel - self.sections.len() {
                    0 => { self.home_sel = self.sel; self.controls = true; self.sel = 0; }
                    1 => return Action::Rescan,
                    2 => return Action::Reboot,
                    _ => return Action::PowerOff,
                },
            },
        }
        Action::None
    }
    pub fn draw(&self, cv: &mut Canvas, t: &mut Text) {
        const BG: u32 = 0x14161F; const DIM: u32 = 0x8990A3; const FG: u32 = 0xF2F4F8; const ROW: u32 = 0x262A39;
        let (w, h) = (cv.w as i32, cv.h as i32);
        let u = (h as f32 / 24.0).max(16.0); // one text row
        let m = (w / 20).max(12);
        cv.rect(0, 0, w, h, BG);
        let (head, accent) = match self.open {
            Some(i) => (self.sections[i].name.as_str(), self.sections[i].color),
            None if self.controls => ("Controls (keyboard)", 0xF2B632),
            None => ("RetroStick", 0xF2B632),
        };
        t.draw(cv, head, m, (u * 2.1) as i32, u * 1.3, FG, w - 2 * m);
        cv.rect(m, (u * 2.7) as i32, (u * 2.5) as i32, (u * 0.14).max(2.0) as i32, accent);

        let row = (u * 1.45) as i32;
        let top = (u * 3.4) as i32;
        let visible = (((h - top) as f32 - u * 1.9) / row as f32).max(1.0) as usize;
        let n = self.len();
        let first = self.sel.saturating_sub(visible / 2).min(n.saturating_sub(visible));
        for (line, i) in (first..n.min(first + visible)).enumerate() {
            let y = top + line as i32 * row;
            let (label, right, color) = match self.open {
                Some(s) => (self.sections[s].games[i].title.clone(), String::new(), accent),
                None if self.controls && i < BUTTONS.len() => (BUTTONS[i].0.to_string(), self.keys.label(i).to_string(), accent),
                None if self.controls => ("Restore standard keys".to_string(), String::new(), DIM),
                None if i < self.sections.len() => {
                    let s = &self.sections[i];
                    (s.name.clone(), s.games.len().to_string(), s.color)
                }
                None => (MENU[i - self.sections.len()].to_string(), String::new(), DIM),
            };
            let on = i == self.sel;
            if on {
                cv.rect(m - 8, y, w - 2 * m + 16, row - 2, ROW);
                cv.rect(m - 8, y, 5, row - 2, color);
            }
            let base = y + (row as f32 * 0.68) as i32;
            let rw = t.width(&right, u * 0.8);
            t.draw(cv, &label, m + 8, base, u * 0.85, if on { FG } else { 0xC3C8D4 }, w - 2 * m - 24 - rw);
            t.draw(cv, &right, w - m - 8 - rw, base, u * 0.8, DIM, rw + 4);
        }
        if n > visible {
            let track = visible as i32 * row;
            let bar = (track * visible as i32 / n as i32).max(12);
            let y = top + (track - bar) * first as i32 / (n - visible).max(1) as i32;
            cv.rect(w - m / 2, y, 4, bar, 0x4A5066);
        }
        if self.open.is_none() && !self.controls && self.sections.iter().all(|s| s.name == "Built-in games") {
            t.draw(cv, "No games yet: copy ROMs to the ROMS drive, one folder per console.", m + 8, h - (u * 2.2) as i32, u * 0.7, 0xF2B632, w - 2 * m);
        }
        let help = if self.controls { "Enter: change the key    Esc: back    In a game: Esc quits, F1 opens emulator settings" }
            else { "A / Enter: select    B / Esc: back    In a game: Select+Start or Esc quits" };
        t.draw(cv, help, m + 8, h - (u * 0.7) as i32, u * 0.62, DIM, w - 2 * m);
        if let Some(b) = self.waiting {
            cv.rect(m, h / 2 - (u * 2.0) as i32, w - 2 * m, (u * 4.0) as i32, 0x2B4A6F);
            t.draw(cv, &format!("Press the new key for {}", BUTTONS[b].0), m + 16, h / 2 + (u * 0.1) as i32, u * 0.8, FG, w - 2 * m - 32);
            t.draw(cv, "Esc: cancel", m + 16, h / 2 + (u * 1.3) as i32, u * 0.65, 0xC5D3E3, w - 2 * m - 32);
        }
        if let Some(msg) = &self.message {
            cv.rect(m, h / 2 - (u * 2.0) as i32, w - 2 * m, (u * 4.0) as i32, 0x5A2430);
            t.draw(cv, msg, m + 16, h / 2 + (u * 0.1) as i32, u * 0.8, FG, w - 2 * m - 32);
            t.draw(cv, "Press any button", m + 16, h / 2 + (u * 1.3) as i32, u * 0.65, 0xD9B8BE, w - 2 * m - 32);
        }
    }
}

/// Only consoles that have games are listed.
pub fn sections(root: &std::path::Path, builtin: Vec<Game>) -> Vec<Section> {
    let mut v: Vec<Section> = SYSTEMS.iter()
        .map(|s| Section { name: s.name.into(), color: s.color, games: crate::systems::scan(root, s) })
        .filter(|s| !s.games.is_empty())
        .collect();
    if !builtin.is_empty() { v.push(Section { name: "Built-in games".into(), color: 0xF2B632, games: builtin }); }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ui(n: usize) -> Ui {
        let games = (0..n).map(|i| Game { title: format!("Game {i}"), path: None, core: "x".into() }).collect();
        Ui::new(vec![Section { name: "S".into(), color: 1, games }], Keys::default())
    }
    #[test]
    fn open_play_and_back() {
        let mut u = ui(3);
        assert_eq!(u.key(Key::Ok), Action::None);
        u.key(Key::Down);
        assert!(matches!(u.key(Key::Ok), Action::Play(g) if g.title == "Game 1"));
        u.key(Key::Back);
        assert_eq!(u.open, None);
        u.key(Key::Up); // wraps to the last entry
        assert_eq!(u.key(Key::Ok), Action::PowerOff);
    }
    #[test]
    fn message_swallows_one_key() {
        let mut u = ui(1);
        u.message = Some("x".into());
        assert_eq!(u.key(Key::Ok), Action::None);
        assert_eq!(u.open, None);
    }
    #[test]
    fn no_sections_still_works() {
        let mut u = Ui::new(vec![], Keys::default());
        u.key(Key::Down);
        assert_eq!(u.key(Key::Ok), Action::Rescan);
    }
    #[test]
    fn controls_screen() {
        let mut u = ui(1);
        u.key(Key::Down); // Controls comes after the one section
        assert_eq!(u.key(Key::Ok), Action::None);
        u.key(Key::Down);
        assert_eq!(u.key(Key::Ok), Action::SetKey(1));
        u.keys.set(1, 37);
        u.key(Key::Up); u.key(Key::Up); // wraps to "Restore standard keys"
        assert_eq!(u.key(Key::Ok), Action::SaveKeys);
        assert_eq!(u.keys, Keys::default());
        u.key(Key::Back);
        assert_eq!((u.controls, u.sel), (false, 1));
    }
    #[test]
    fn draws_at_odd_sizes() {
        let mut t = Text::new();
        for (w, h) in [(320, 200), (640, 480), (800, 600), (1366, 768), (1920, 1080)] {
            let mut cv = Canvas::new(w, h);
            let mut u = ui(500);
            u.draw(&mut cv, &mut t);
            u.key(Key::Ok);
            u.key(Key::Up);
            u.message = Some("a very long message ".repeat(20));
            u.draw(&mut cv, &mut t);
            u.key(Key::Ok); // closes the message
            u.key(Key::Back); u.key(Key::Down); u.key(Key::Ok);
            assert!(u.controls);
            u.waiting = Some(4);
            u.draw(&mut cv, &mut t);
            assert!(cv.px.iter().any(|p| *p == 0xF2F4F8));
        }
    }
}
