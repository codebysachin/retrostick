//! The logo, and the full-screen picture shown while starting, restarting and shutting down.
use crate::ui::{Canvas, Text};

pub struct Logo { pub w: usize, pub h: usize, px: Vec<Option<u32>> }

impl Logo {
    /// logo.txt (made by branding/logo.py): a list of colours, an empty line, then one character per pixel.
    pub fn load() -> Logo {
        let (colours, rows) = include_str!("../logo.txt").split_once("\n\n").expect("logo.txt");
        let find = |c: char| colours.lines().find(|l| l.starts_with(c)).map(|l| u32::from_str_radix(&l[2..], 16).expect("colour"));
        let rows: Vec<&str> = rows.lines().collect();
        Logo { w: rows[0].len(), h: rows.len(), px: rows.iter().flat_map(|r| r.chars().map(find)).collect() }
    }
    /// Every logo pixel becomes a `scale` x `scale` square.
    pub fn draw(&self, cv: &mut Canvas, x: i32, y: i32, scale: i32) {
        for (i, c) in self.px.iter().enumerate() {
            if let Some(c) = c { cv.rect(x + (i % self.w) as i32 * scale, y + (i / self.w) as i32 * scale, scale, scale, *c); }
        }
    }
}

pub fn splash(cv: &mut Canvas, t: &mut Text, msg: &str) {
    let (w, h) = (cv.w as i32, cv.h as i32);
    let logo = Logo::load();
    let (lw, lh) = (logo.w as i32, logo.h as i32);
    let scale = (w * 6 / 10 / lw).min(h / 2 / lh).max(1);
    let y = (h - lh * scale) * 2 / 5;
    let size = (h as f32 / 28.0).max(14.0);
    cv.rect(0, 0, w, h, 0);
    logo.draw(cv, (w - lw * scale) / 2, y, scale);
    let tw = t.width(msg, size).min(w);
    t.draw(cv, msg, (w - tw) / 2, y + lh * scale + (size * 2.6) as i32, size, 0xC3C8D4, w);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn logo_is_complete() {
        let l = Logo::load();
        assert_eq!(l.px.len(), l.w * l.h);
        assert!(l.px.iter().filter(|p| **p == Some(0xE4474B)).count() > 500);
    }
    #[test]
    fn fits_every_screen() {
        let mut t = Text::new();
        for (w, h) in [(320, 200), (640, 480), (800, 600), (1024, 768), (1920, 1080)] {
            let mut cv = Canvas::new(w, h);
            splash(&mut cv, &mut t, "First start: preparing the ROMS partition...");
            assert!(cv.px.contains(&0xE4474B) && cv.px.contains(&0xC3C8D4));
            for y in 0..h { assert_eq!((cv.px[y * w], cv.px[y * w + w - 1]), (0, 0)); } // nothing is cut off at the sides
        }
    }
}
