//! The Wi-Fi and Get games screens.
use crate::hw::{Input, Screen};
use crate::net::{self, Download, Network, Security, OFFERS};
use crate::ui::{draw_box, draw_head, draw_list, metrics, step, Canvas, Key, Press, Row, Text, BLUE, DIM, FG, GOLD, RED, ROW, SOFT};
use std::{path::Path, time::Duration};

const BLUE_LIGHT: u32 = 0x3B8EEA;

pub struct Term<'a> { pub screen: &'a mut Screen, pub cv: &'a mut Canvas, pub text: &'a mut Text, pub input: &'a mut Input }

impl Term<'_> {
    fn pick(&mut self, head: &str, n: usize, row: &dyn Fn(usize) -> Row, sel: &mut usize, note: &str, help: &str) -> Option<usize> {
        *sel = (*sel).min(n.saturating_sub(1));
        loop {
            draw_list(self.cv, self.text, head, BLUE_LIGHT, n, row, *sel, note, help);
            self.screen.show(self.cv);
            match self.input.next() { Key::Ok if n > 0 => return Some(*sel), Key::Back => return None, k => *sel = step(*sel, n, k) }
        }
    }
    fn busy(&mut self, msg: &str, small: &str) { draw_box(self.cv, self.text, BLUE, msg, small); self.screen.show(self.cv); }
    fn tell(&mut self, color: u32, msg: &str) {
        draw_box(self.cv, self.text, color, msg, "Press any button");
        self.screen.show(self.cv);
        self.input.next();
    }
    /// Typing with the keyboard, or with a controller on the letters shown. None: cancelled.
    fn type_in(&mut self, head: &str, start: &str) -> Option<String> {
        let mut e = Entry::new(start);
        loop {
            e.draw(self.cv, self.text, head);
            self.screen.show(self.cv);
            let Some(p) = self.input.press(true, Duration::from_secs(60)) else { continue };
            match e.press(p) { Typing::More => {} Typing::Cancel => return None, Typing::Done => return Some(e.text) }
        }
    }

    pub fn wifi(&mut self) {
        let mut sel = 0;
        'scan: loop {
            draw_head(self.cv, self.text, "Wi-Fi", BLUE_LIGHT, "");
            self.busy("Looking for Wi-Fi networks...", "This can take 15 seconds");
            let found = match net::scan() { Ok(n) => n, Err(e) => return self.tell(RED, &e) };
            loop {
                let (on, ip) = net::status();
                let extra = if on.is_some() { 3 } else { 2 }; // Other network, Search again, Forget
                let row = |i: usize| match found.get(i) {
                    Some(n) => Row::new(&n.name(), &right(n, on.as_deref() == Some(&n.ssid)), BLUE_LIGHT),
                    None => Row::new(["Search again", "Other network...", "Disconnect and forget this network"][i - found.len()], "", DIM),
                };
                let note = match (&on, &ip) {
                    (Some(s), Some(ip)) => format!("Connected to {} with address {ip}", String::from_utf8_lossy(s)),
                    (None, Some(ip)) => format!("Connected by network cable with address {ip}"),
                    _ if found.is_empty() => "No networks found.".into(),
                    _ => String::new(),
                };
                let Some(i) = self.pick("Wi-Fi", found.len() + extra, &row, &mut sel, &note, "A / Enter: connect    B / Esc: back") else { return };
                let (ssid, security) = match found.get(i) {
                    Some(n) => (n.ssid.clone(), n.security),
                    None => match i - found.len() {
                        0 => continue 'scan,
                        1 => match self.type_in("Name of the network", "") { Some(s) if !s.is_empty() && s.len() <= 32 => (s.into_bytes(), Security::Password), _ => continue },
                        _ => { net::forget(); continue }
                    },
                };
                let name = String::from_utf8_lossy(&ssid).into_owned();
                let password = match security {
                    Security::Unsupported => { self.tell(RED, "This network uses a kind of security that RetroStick does not support. WPA2 works."); continue }
                    Security::Open => None,
                    Security::Password => match self.type_in(&format!("Password for {name}"), "") {
                        None => continue,
                        Some(p) if !net::password_ok(&p) => { self.tell(RED, "A Wi-Fi password has at least 8 letters, digits or signs."); continue }
                        p => p,
                    },
                };
                self.busy(&format!("Connecting to {name}..."), "This can take half a minute");
                match net::join(&ssid, password.as_deref()) {
                    Ok(()) => return self.tell(BLUE, "Connected. RetroStick will use this network from now on."),
                    Err(e) => self.tell(RED, &e),
                }
            }
        }
    }

    /// Returns true if a game was added.
    pub fn get_games(&mut self, roms: &Path) -> bool {
        draw_head(self.cv, self.text, "Get games", GOLD, "");
        if net::status().1.is_none() {
            self.tell(BLUE, "Not connected yet. Choose a Wi-Fi network first, or plug in a network cable.");
            self.wifi();
            if net::status().1.is_none() { return false; }
        }
        let (mut sel, mut added, mut typed) = (0, false, String::from("https://"));
        loop {
            let row = |i: usize| match i.checked_sub(1).map(|i| &OFFERS[i]) {
                None => Row::new("Enter a web address...", "", GOLD),
                Some(o) => {
                    let have = roms.join(o.dir).join(o.file).exists();
                    Row::new(&format!("{}: {}", o.name, o.about), if have { "Downloaded" } else { net::console(o.dir).name }, net::console(o.dir).color)
                }
            };
            let Some(i) = self.pick("Get games", OFFERS.len() + 1, &row, &mut sel, "Free games, downloaded from their makers", "A / Enter: download    B / Esc: back") else { return added };
            let (url, dir, file) = if let Some(o) = i.checked_sub(1).map(|i| &OFFERS[i]) { (o.url.to_string(), o.dir, o.file.to_string()) } else {
                let Some(t) = self.type_in("Web address of a game file", &typed) else { continue };
                typed = t;
                let (url, file, fits) = match net::parse_url(&typed) { Ok(v) => v, Err(e) => { self.tell(RED, &e); continue } };
                let mut s = 0;
                let which = if fits.len() == 1 { Some(0) } else {
                    self.pick("Which console is it for?", fits.len(), &|i| Row::new(fits[i].name, "", fits[i].color), &mut s, &file, "A / Enter: select    B / Esc: cancel") };
                let Some(w) = which else { continue };
                (url, fits[w].dir, file)
            };
            let dest = roms.join(dir).join(&file);
            if dest.exists() { self.tell(BLUE, &format!("You already have {file}, in {}.", net::console(dir).name)); continue; }
            match self.download(&url, dest, &file) {
                None => {}
                Some(Ok(())) => { added = true; typed = "https://".into(); self.tell(BLUE, &format!("{file} is ready. Find it under {}.", net::console(dir).name)); }
                Some(Err(e)) => self.tell(RED, &e),
            }
        }
    }

    fn download(&mut self, url: &str, dest: std::path::PathBuf, name: &str) -> Option<Result<(), String>> {
        self.busy(&format!("Downloading {name}"), "Connecting...");
        net::set_clock();
        let mut d = match Download::start(url, dest) { Ok(d) => d, Err(e) => return Some(Err(e)) };
        loop {
            if let Some(Press::Key(Key::Back)) = self.input.press(false, Duration::from_millis(300)) { return None; }
            if let Some(r) = d.finished() { return Some(r); }
            let (got, all) = d.progress();
            self.busy(&format!("Downloading {name}"), &format!("{}    B / Esc: cancel", size(got, all)));
        }
    }
}

fn right(n: &Network, connected: bool) -> String {
    if connected { return "Connected".into(); }
    let s = match n.signal { -60..=0 => "strong", -75..=-61 => "good", _ => "weak" };
    match n.security { Security::Open => format!("open, {s}"), Security::Password => s.into(), Security::Unsupported => "not supported".into() }
}

fn size(got: u64, all: Option<u64>) -> String {
    let f = |b: u64| if b < 1_000_000 { format!("{} KB", b.div_ceil(1000)) } else { format!("{:.1} MB", b as f64 / 1e6) };
    match all { Some(a) if a >= got && a > 0 => format!("{} of {} ({}%)", f(got), f(a), got * 100 / a), _ => f(got) }
}

#[derive(PartialEq, Debug)]
enum Typing { More, Done, Cancel }

/// A line of text and the letters on screen to write it with a controller.
struct Entry { text: String, page: usize, row: usize, col: usize }

const PAGES: [[&str; 4]; 3] = [
    ["1234567890", "qwertyuiop", "asdfghjkl-", "zxcvbnm./_"],
    ["1234567890", "QWERTYUIOP", "ASDFGHJKL-", "ZXCVBNM./_"],
    ["!@#$%^&*()", "-_=+[]{}\\|", ";:'\",.<>/?", "`~@:/.-_%&"],
];
const ACTIONS: [[&str; 3]; 4] = [["ABC", "#+=", "abc"], ["Space"; 3], ["Erase"; 3], ["Done"; 3]];

impl Entry {
    fn new(text: &str) -> Entry { Entry { text: text.into(), page: 0, row: 1, col: 0 } }
    fn add(&mut self, c: char) { if self.text.len() < 400 { self.text.push(c); } }
    fn press(&mut self, p: Press) -> Typing {
        let cols = if self.row < 4 { 10 } else { 4 };
        match p {
            Press::Char(c) => self.add(c),
            Press::Erase => { self.text.pop(); }
            Press::Done => return Typing::Done,
            Press::Key(Key::Back) => return Typing::Cancel,
            Press::Key(Key::PageUp) => self.col = (self.col + cols - 1) % cols,
            Press::Key(Key::PageDown) => self.col = (self.col + 1) % cols,
            Press::Key(k @ (Key::Up | Key::Down)) => {
                let (was, now) = (self.row, step(self.row, 5, k));
                // The last row has 4 wide buttons under the 10 letters.
                if was == 4 && now != 4 { self.col = (self.col * 10 + 5) / 4; } else if was != 4 && now == 4 { self.col = self.col * 4 / 10; }
                self.row = now;
            }
            Press::Key(Key::Ok) if self.row < 4 => self.add(PAGES[self.page][self.row].as_bytes()[self.col] as char),
            Press::Key(Key::Ok) => match self.col { 0 => self.page = (self.page + 1) % 3, 1 => self.add(' '), 2 => { self.text.pop(); } _ => return Typing::Done },
        }
        Typing::More
    }
    fn draw(&self, cv: &mut Canvas, t: &mut Text, head: &str) {
        draw_head(cv, t, head, BLUE_LIGHT, "Keyboard: type, then Enter; Esc cancels    Controller: A types, X or Y erases, Start finishes, B cancels");
        let ((u, m), w) = (metrics(cv), cv.w as i32);
        let (inner, size, y) = (w - 2 * m, u * 0.95, (u * 3.6) as i32);
        cv.rect(m, y, inner, (u * 1.8) as i32, ROW);
        // A long text keeps its end in view.
        let mut shown = self.text.as_str();
        while t.width(shown, size) > inner - (u * 1.2) as i32 { let mut c = shown.chars(); c.next(); shown = c.as_str(); }
        t.draw(cv, shown, m + 10, y + (u * 1.2) as i32, size, FG, inner);
        cv.rect(m + 12 + t.width(shown, size), y + (u * 0.35) as i32, 2, (u * 1.1) as i32, GOLD);
        let (top, rh) = (y + (u * 2.6) as i32, (u * 2.2) as i32);
        for r in 0..5 {
            let cols = if r < 4 { 10 } else { 4 };
            let cw = inner / cols as i32;
            for c in 0..cols {
                let on = (r, c) == (self.row, self.col);
                let label = if r < 4 { PAGES[self.page][r][c..c + 1].to_string() } else { ACTIONS[c][self.page].to_string() };
                let (x, y) = (m + c as i32 * cw, top + r as i32 * rh);
                cv.rect(x, y, cw - 4, rh - 4, if on { BLUE_LIGHT } else { ROW });
                let lw = t.width(&label, size);
                t.draw(cv, &label, x + (cw - 4 - lw) / 2, y + (rh as f32 * 0.62) as i32, size, if on { FG } else { SOFT }, cw);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn types_with_a_controller() {
        let mut e = Entry::new("");
        let k = |e: &mut Entry, s: &str| s.chars().map(|c| e.press(match c { 'u' => Press::Key(Key::Up), 'd' => Press::Key(Key::Down), 'l' => Press::Key(Key::PageUp), 'r' => Press::Key(Key::PageDown), 'o' => Press::Key(Key::Ok), 'x' => Press::Erase, 's' => Press::Done, _ => Press::Key(Key::Back) })).last().unwrap();
        k(&mut e, "orodo"); // q, w, then s below it
        assert_eq!(e.text, "qws");
        k(&mut e, "x"); // and erase it
        assert_eq!(e.text, "qw");
        k(&mut e, "ddo"); // the page button, below the left letters
        assert_eq!((e.row, e.page), (4, 1));
        k(&mut e, "ro"); // space
        assert_eq!(e.text, "qw ");
        assert_eq!(k(&mut e, "rro"), Typing::Done);
        assert_eq!(k(&mut e, "b"), Typing::Cancel);
        assert_eq!(e.press(Press::Done), Typing::Done);
    }
    #[test]
    fn every_character_is_on_screen() {
        for c in 33..127u8 { assert!(PAGES.iter().flatten().any(|r| r.as_bytes().contains(&c)), "{}", c as char); }
        assert!(PAGES.iter().flatten().all(|r| r.len() == 10));
    }
    #[test]
    fn draws_at_odd_sizes() {
        let mut t = Text::new();
        for (w, h) in [(320, 200), (640, 480), (800, 600), (1920, 1080)] {
            let mut cv = Canvas::new(w, h);
            let mut e = Entry::new(&"https://example.org/".repeat(15));
            for _ in 0..5 { e.draw(&mut cv, &mut t, "Web address of a game file"); e.press(Press::Key(Key::Down)); }
            assert!(cv.px.contains(&BLUE_LIGHT));
        }
    }
    #[test]
    fn shows_sizes() {
        assert_eq!(size(1, None), "1 KB");
        assert_eq!(size(1_300_000, Some(2_600_000)), "1.3 MB of 2.6 MB (50%)");
    }
}
