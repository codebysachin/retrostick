//! Test helper: a virtual 8BitDo SN30 Pro as Linux's xpad driver presents it or, with the argument "ds4",
//! a PS4 controller as the generic HID driver presents it. Keypad keys press its buttons:
//! 1 bottom, 2 right, 3 left, 4 top, 5 L, 6 R, 7 Select, 8 Start, 9 / 0 / + / - D-pad up / down / left / right.
use std::{fs::{File, OpenOptions}, io::{Read, Write}, os::fd::AsRawFd, process::exit, thread};
extern "C" { fn ioctl(fd: i32, req: i32, ...) -> i32; }
/// Bottom, right, left, top, L, R, Select, Start, then the rest.
const SN30: [u16; 11] = [0x130, 0x131, 0x133, 0x134, 0x136, 0x137, 0x13a, 0x13b, 0x13c, 0x13d, 0x13e];
const DS4: [u16; 14] = [0x131, 0x132, 0x130, 0x133, 0x134, 0x135, 0x138, 0x139, 0x136, 0x137, 0x13a, 0x13b, 0x13c, 0x13d];
fn event(ty: u16, code: u16, val: i32) -> [u8; 16] {
    let mut e = [0; 16];
    e[8..10].copy_from_slice(&ty.to_le_bytes()); e[10..12].copy_from_slice(&code.to_le_bytes()); e[12..].copy_from_slice(&val.to_le_bytes());
    e
}
fn main() {
    let ds4 = std::env::args().nth(1).as_deref() == Some("ds4");
    let keys: &'static [u16] = if ds4 { &DS4 } else { &SN30 };
    let keyboards: Vec<File> = (0..16).filter_map(|i| File::open(format!("/dev/input/event{i}")).ok()).collect();
    let mut u = OpenOptions::new().write(true).open("/dev/uinput").expect("uinput");
    let fd = u.as_raw_fd();
    let mut dev = vec![0u8; 1116];
    let name: &[u8] = if ds4 { b"Sony Interactive Entertainment Wireless Controller" } else { b"8BitDo SN30 Pro" };
    dev[..name.len()].copy_from_slice(name);
    for (i, v) in (if ds4 { [3u16, 0x054c, 0x09cc, 0x111] } else { [3, 0x2dc8, 0x6001, 0x114] }).iter().enumerate() { dev[80 + 2 * i..82 + 2 * i].copy_from_slice(&v.to_le_bytes()); }
    unsafe {
        for ev in [1, 3] { ioctl(fd, 0x40045564, ev); }
        for k in keys { ioctl(fd, 0x40045565, *k as i32); }
        for (a, lo, hi) in [(0, -32768, 32767), (1, -32768, 32767), (2, 0, 255), (3, -32768, 32767), (4, -32768, 32767), (5, 0, 255), (16, -1, 1), (17, -1, 1i32)] {
            ioctl(fd, 0x40045567, a);
            let (lo, hi) = if ds4 && a < 6 { (0, 255) } else { (lo, hi) };
            let a = a as usize * 4;
            dev[92 + a..96 + a].copy_from_slice(&i32::to_le_bytes(hi)); dev[348 + a..352 + a].copy_from_slice(&i32::to_le_bytes(lo));
        }
        u.write_all(&dev).expect("describe");
        if ioctl(fd, 0x5501) < 0 { exit(1) }
    }
    if ds4 { // sticks rest in the middle of 0..255
        for a in [0, 1, 2, 5] { let _ = u.write_all(&event(3, a, 128)); }
        let _ = u.write_all(&event(0, 0, 0));
    }
    let hs: Vec<_> = keyboards.into_iter().map(|mut k| { let mut u = u.try_clone().unwrap(); thread::spawn(move || {
        let mut e = [0u8; 16];
        while k.read_exact(&mut e).is_ok() {
            let (ty, code, val) = (e[8], u16::from_le_bytes([e[10], e[11]]), e[12] as i32);
            if ty != 1 || val > 1 { continue; }
            let out = match code {
                79 => (1, keys[0], val), 80 => (1, keys[1], val), 81 => (1, keys[2], val), 75 => (1, keys[3], val),
                76 => (1, keys[4], val), 77 => (1, keys[5], val), 71 => (1, keys[6], val), 72 => (1, keys[7], val),
                73 => (3, 17, -val), 82 => (3, 17, val), 78 => (3, 16, -val), 74 => (3, 16, val), _ => continue,
            };
            let _ = u.write_all(&event(out.0, out.1, out.2)); let _ = u.write_all(&event(0, 0, 0));
        }
    }) }).collect();
    for h in hs { let _ = h.join(); }
}
