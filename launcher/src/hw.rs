//! Linux framebuffer and evdev input, through plain system calls.
use crate::ui::{Canvas, Key, Press};
use std::{collections::HashMap, fs::{File, OpenOptions}, io::{self, Read}, os::fd::AsRawFd, os::unix::fs::OpenOptionsExt, path::PathBuf, time::{Duration, Instant}};

#[repr(C)] #[derive(Clone, Copy, Default)]
struct Bitfield { offset: u32, length: u32, msb_right: u32 }
#[repr(C)] #[derive(Clone, Copy, Default)]
struct VarInfo { xres: u32, yres: u32, xres_v: u32, yres_v: u32, xoff: u32, yoff: u32, bpp: u32, gray: u32, r: Bitfield, g: Bitfield, b: Bitfield, a: Bitfield, rest: [u32; 20] }
#[repr(C)]
struct FixInfo { id: [u8; 16], smem_start: libc::c_ulong, smem_len: u32, kind: u32, aux: u32, visual: u32, steps: [u16; 3], line_length: u32, mmio_start: libc::c_ulong, mmio_len: u32, accel: u32, caps: u16, reserved: [u16; 2] }

pub struct Screen { file: File, map: *mut u8, len: usize, v: VarInfo, pitch: usize }

impl Screen {
    pub fn open() -> io::Result<Screen> {
        let file = OpenOptions::new().read(true).write(true).open("/dev/fb0")?;
        let mut v = VarInfo::default();
        let mut f: FixInfo = unsafe { std::mem::zeroed() };
        let fd = file.as_raw_fd();
        unsafe {
            if libc::ioctl(fd, 0x4600, &mut v) < 0 || libc::ioctl(fd, 0x4602, &mut f) < 0 { return Err(io::Error::last_os_error()); }
        }
        if !matches!(v.bpp, 16 | 24 | 32) { return Err(io::Error::other(format!("unsupported colour depth {}", v.bpp))); }
        let (pitch, len) = (f.line_length as usize, f.smem_len as usize);
        if pitch < (v.xres * v.bpp / 8) as usize || len < pitch * v.yres as usize { return Err(io::Error::other("bad framebuffer size")); }
        let map = unsafe { libc::mmap(std::ptr::null_mut(), len, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED, fd, 0) };
        if map == libc::MAP_FAILED { return Err(io::Error::last_os_error()); }
        Ok(Screen { file, map: map as *mut u8, len, v, pitch })
    }
    pub fn size(&self) -> (usize, usize) { (self.v.xres as usize, self.v.yres as usize) }
    pub fn show(&mut self, cv: &Canvas) {
        let bytes = (self.v.bpp / 8) as usize;
        let conv = |c: u32, f: Bitfield, s: u32| ((c >> s & 255) >> 8u32.saturating_sub(f.length)) << f.offset;
        self.v.yoff = 0;
        unsafe { libc::ioctl(self.file.as_raw_fd(), 0x4606, &self.v); } // pan to the top; failure is harmless
        let fb = unsafe { std::slice::from_raw_parts_mut(self.map, self.len) };
        let mut line = vec![0u8; cv.w * bytes];
        for (y, src) in cv.px.chunks(cv.w).enumerate() {
            for (d, c) in line.chunks_mut(bytes).zip(src) {
                let p = conv(*c, self.v.r, 16) | conv(*c, self.v.g, 8) | conv(*c, self.v.b, 0);
                d.copy_from_slice(&p.to_le_bytes()[..bytes]);
            }
            fb[y * self.pitch..][..line.len()].copy_from_slice(&line);
        }
    }
}
impl Drop for Screen { fn drop(&mut self) { unsafe { libc::munmap(self.map.cast(), self.len); } } }

/// Hides the text console behind the menu (KD_GRAPHICS) and brings it back.
pub fn console_graphics(on: bool) {
    if let Ok(t) = OpenOptions::new().read(true).write(true).open("/dev/tty1") {
        unsafe { libc::ioctl(t.as_raw_fd(), 0x4B3A, on as libc::c_int); }
    }
}

const EV_SIZE: usize = std::mem::size_of::<libc::timeval>() + 8;

/// An open input device, the range of its axes, and whether it is a PS4 controller.
type Device = (File, HashMap<u16, (i32, i32)>, bool);

/// This kernel has no PS4 driver, so the generic one numbers the buttons in Sony's own order:
/// Square, Cross, Circle, Triangle, L1, R1, L2, R2, Share, Options. Gives the usual codes instead.
pub fn ps4_code(code: u16) -> u16 {
    match code { 0x130 => 0x133, 0x131 => 0x130, 0x132 => 0x131, 0x133 => 0x134, 0x134 => 0x136, 0x135 => 0x137, 0x139 => 0x13b, 0x136..=0x13d => 0x13c, c => c }
}

pub struct Input { devs: HashMap<PathBuf, Device>, held: Option<(Key, Instant)>, axis: HashMap<(PathBuf, u16), i32>, scanned: Option<Instant>, shift: bool, caps: bool }

pub fn map_key(code: u16) -> Option<Key> {
    Some(match code {
        103 | 0x220 => Key::Up,
        108 | 0x221 => Key::Down,
        104 | 105 | 0x222 | 0x136 => Key::PageUp,    // PgUp, Left, d-pad left, L1
        109 | 106 | 0x223 | 0x137 => Key::PageDown,  // PgDn, Right, d-pad right, R1
        28 | 96 | 57 | 0x130 | 0x13b | 0x120 => Key::Ok, // Enter, Space, A, Start, joystick button 1
        1 | 14 | 0x131 | 0x121 => Key::Back,         // Esc, Backspace, B, joystick button 2
        _ => return None,
    })
}

/// Turns an axis position into -1, 0 or 1 using the range the device reports.
pub fn axis_dir(v: i32, min: i32, max: i32) -> i32 {
    // Distance from the centre, doubled so that a -1..1 d-pad needs no rounding.
    let (off, limit) = (2 * v as i64 - (min as i64 + max as i64), (max as i64 - min as i64) / 2);
    if off < -limit { -1 } else if off > limit { 1 } else { 0 }
}

impl Input {
    /// Opens the keyboard and controllers right away: create this before drawing, so that a key pressed
    /// the moment the menu appears is not lost.
    pub fn new() -> Self {
        let mut i = Input { devs: HashMap::new(), held: None, axis: HashMap::new(), scanned: None, shift: false, caps: false };
        i.rescan();
        i
    }
    /// Picks up controllers plugged in while running.
    fn rescan(&mut self) {
        if self.scanned.is_some_and(|t| t.elapsed() < Duration::from_secs(1)) { return; }
        self.scanned = Some(Instant::now());
        for e in std::fs::read_dir("/dev/input").into_iter().flatten().flatten() {
            let p = e.path();
            if !e.file_name().to_string_lossy().starts_with("event") || self.devs.contains_key(&p) { continue; }
            let Ok(f) = OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC).open(&p) else { continue };
            let mut ranges = HashMap::new();
            for a in [0u16, 1, 16, 17] {
                let mut info = [0i32; 6];
                let req = 0x8018_4540u32 + a as u32; // EVIOCGABS(a)
                if unsafe { libc::ioctl(f.as_raw_fd(), req as _, info.as_mut_ptr()) } >= 0 && info[2] > info[1] {
                    ranges.insert(a, (info[1], info[2]));
                }
            }
            let mut id = [0u16; 4]; // bus, vendor, product, version
            unsafe { libc::ioctl(f.as_raw_fd(), 0x8008_4502u32 as _, id.as_mut_ptr()); } // EVIOCGID
            self.devs.insert(p, (f, ranges, id[1] == 0x054c && matches!(id[2], 0x05c4 | 0x09cc)));
        }
    }
    /// Waits for one keyboard key, whatever it is. Esc or a controller button gives None.
    pub fn capture(&mut self) -> Option<u16> {
        self.held = None;
        loop {
            self.rescan();
            let mut fds: Vec<_> = self.devs.values().map(|(f, ..)| libc::pollfd { fd: f.as_raw_fd(), events: libc::POLLIN, revents: 0 }).collect();
            unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as _, 1000); }
            let mut gone = Vec::new();
            for (p, (f, ..)) in self.devs.iter_mut() {
                let mut buf = [0u8; EV_SIZE];
                loop {
                    match f.read(&mut buf) {
                        Ok(n) if n == EV_SIZE => {}
                        Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                        _ => { gone.push(p.clone()); break }
                    }
                    let b = &buf[EV_SIZE - 8..];
                    let (ty, code) = (u16::from_le_bytes([b[0], b[1]]), u16::from_le_bytes([b[2], b[3]]));
                    if ty != 1 || i32::from_le_bytes([b[4], b[5], b[6], b[7]]) != 1 { continue; } // presses only
                    match code { 1 | 0x120..=0x13f | 0x220..=0x223 => return None, 0..=0xff => return Some(code), _ => {} }
                }
            }
            for p in gone { self.devs.remove(&p); }
        }
    }
    /// Waits for the next key press; held directions repeat.
    pub fn next(&mut self) -> Key {
        loop { if let Some(Press::Key(k)) = self.press(false, Duration::from_secs(60)) { return k; } }
    }
    /// Waits up to `wait` for a press. With `typing`, keyboard keys give characters.
    pub fn press(&mut self, typing: bool, wait: Duration) -> Option<Press> {
        let end = Instant::now() + wait;
        loop {
            self.rescan();
            let mut fds: Vec<_> = self.devs.values().map(|(f, ..)| libc::pollfd { fd: f.as_raw_fd(), events: libc::POLLIN, revents: 0 }).collect();
            let until = self.held.map_or(end, |(_, t)| t.min(end));
            // Rounded up, or the last part of a millisecond would spin.
            let ms = (until.saturating_duration_since(Instant::now()).as_micros() as u64).div_ceil(1000).min(1000) as i32;
            unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as _, ms); }
            let (mut got, mut gone) = (None, Vec::new());
            for (p, (f, ranges, ps4)) in self.devs.iter_mut() {
                let mut buf = [0u8; EV_SIZE];
                loop {
                    match f.read(&mut buf) {
                        Ok(n) if n == EV_SIZE => {}
                        Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                        _ => { gone.push(p.clone()); break }
                    }
                    let b = &buf[EV_SIZE - 8..];
                    let (ty, code) = (u16::from_le_bytes([b[0], b[1]]), u16::from_le_bytes([b[2], b[3]]));
                    let code = if *ps4 && ty == 1 { ps4_code(code) } else { code };
                    let val = i32::from_le_bytes([b[4], b[5], b[6], b[7]]);
                    match (ty, code, val) { (1, 42 | 54, _) => self.shift = val != 0, (1, 58, 1) => self.caps = !self.caps, _ => {} }
                    let key = match ty {
                        1 if typing && (val == 1 || val == 2) && typed(code, self.shift, self.caps, val == 2).is_some() => typed(code, self.shift, self.caps, val == 2),
                        1 if val == 1 => map_key(code).map(Press::Key),
                        1 if val == 0 => { if self.held.is_some_and(|(k, _)| map_key(code) == Some(k)) { self.held = None } None }
                        3 => match ranges.get(&code) {
                            None => None,
                            Some((lo, hi)) => {
                                let d = axis_dir(val, *lo, *hi);
                                if self.axis.insert((p.clone(), code), d).unwrap_or(0) == d { None } else {
                                    match (code % 16 == 1, d) {
                                        (_, 0) => { self.held = None; None }
                                        (true, -1) => Some(Press::Key(Key::Up)),
                                        (true, _) => Some(Press::Key(Key::Down)),
                                        (false, -1) => Some(Press::Key(Key::PageUp)),
                                        (false, _) => Some(Press::Key(Key::PageDown)),
                                    }
                                }
                            }
                        },
                        _ => None,
                    };
                    if let Some(k) = key {
                        self.held = match k { Press::Key(k) if !matches!(k, Key::Ok | Key::Back) => Some((k, Instant::now() + Duration::from_millis(400))), _ => None };
                        got = Some(k);
                        break; // later events stay queued for the next call
                    }
                }
                if got.is_some() { break; }
            }
            for p in gone { self.devs.remove(&p); self.held = None; }
            if got.is_some() { return got; }
            if let Some((k, t)) = self.held {
                if Instant::now() >= t { self.held = Some((k, Instant::now() + Duration::from_millis(80))); return Some(Press::Key(k)); }
            }
            if Instant::now() >= end { return None; }
        }
    }
}

/// What a key means while typing (US layout). None: it keeps its menu meaning, such as the arrows and Esc.
fn typed(code: u16, shift: bool, caps: bool, repeat: bool) -> Option<Press> {
    const ROWS: [(u16, &str, &str); 5] = [(2, "1234567890-=", "!@#$%^&*()_+"), (16, "qwertyuiop[]", "QWERTYUIOP{}"), (30, "asdfghjkl;'`", "ASDFGHJKL:\"~"),
        (43, "\\zxcvbnm,./", "|ZXCVBNM<>?"), (71, "789-456+1230.", "789-456+1230.")];
    match code {
        14 | 0x133 | 0x134 => return Some(Press::Erase),    // Backspace, and the left and top controller buttons
        28 | 96 | 0x13b => return (!repeat).then_some(Press::Done), // Enter, Start
        57 => return Some(Press::Char(' ')),
        55 => return Some(Press::Char('*')),
        98 => return Some(Press::Char('/')),
        _ => {}
    }
    let (first, low, high) = ROWS.iter().find(|(f, l, _)| (*f..*f + l.len() as u16).contains(&code))?;
    let at = |s: &str| s.as_bytes()[(code - first) as usize] as char;
    Some(Press::Char(if shift != (caps && at(low).is_ascii_alphabetic()) { at(high) } else { at(low) }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ps4_buttons() {
        let key = |c| map_key(ps4_code(c));
        assert_eq!([0x130, 0x131, 0x132, 0x139].map(key), [None, Some(Key::Ok), Some(Key::Back), Some(Key::Ok)]);
        assert_eq!([0x134, 0x135].map(key), [Some(Key::PageUp), Some(Key::PageDown)]);
    }
    #[test]
    fn typing() {
        let t = |c, s, l| typed(c, s, l, false);
        assert_eq!([t(30, false, false), t(30, true, false), t(30, false, true), t(30, true, true)], ['a', 'A', 'A', 'a'].map(|c| Some(Press::Char(c))));
        assert_eq!([t(2, false, true), t(39, true, false), t(53, false, false), t(83, false, false)], ['1', ':', '/', '.'].map(|c| Some(Press::Char(c))));
        assert_eq!([t(14, false, false), t(28, false, false), t(1, false, false), t(103, false, false)], [Some(Press::Erase), Some(Press::Done), None, None]);
        let mut all: Vec<char> = (0..128).flat_map(|c| [t(c, false, false), t(c, true, false)]).filter_map(|p| match p { Some(Press::Char(c)) => Some(c), _ => None }).collect();
        all.sort_unstable(); all.dedup();
        assert_eq!(all.len(), 95); // every printable ASCII character can be typed
    }
    #[test]
    fn axes() {
        assert_eq!(axis_dir(0, 0, 255), -1);
        assert_eq!(axis_dir(127, 0, 255), 0);
        assert_eq!(axis_dir(255, 0, 255), 1);
        assert_eq!(axis_dir(1, -1, 1), 1); // hat
        assert_eq!(axis_dir(0, -1, 1), 0);
        assert_eq!(axis_dir(-32768, -32768, 32767), -1);
    }
}
