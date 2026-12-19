//! Test helper inside the virtual PC: the router behind a simulated Wi-Fi network. Gives out one address
//! (DHCP) and serves a game, a slow file and a web page that pretends to be a game.
//! Usage: fakenet INTERFACE GAME
use std::{ffi::CString, io::{Read, Write}, net::{TcpListener, UdpSocket}, os::fd::AsRawFd, thread, time::Duration};
extern "C" { fn setsockopt(fd: i32, level: i32, name: i32, val: *const std::ffi::c_void, len: u32) -> i32; }
fn dhcp(dev: String) {
    let s = UdpSocket::bind("0.0.0.0:67").expect("dhcp");
    let d = CString::new(dev).unwrap();
    assert_eq!(unsafe { setsockopt(s.as_raw_fd(), 1, 25, d.as_ptr().cast(), d.as_bytes().len() as u32) }, 0); // SO_BINDTODEVICE
    s.set_broadcast(true).unwrap();
    let mut b = [0u8; 1500];
    while let Ok((n, _)) = s.recv_from(&mut b) {
        if n < 244 { continue; }
        let Some(i) = (240..n - 2).find(|i| b[*i] == 53 && b[i + 1] == 1) else { continue };
        let kind = match b[i + 2] { 1 => 2, 3 => 5, _ => continue }; // discover: offer, request: ack
        let mut r = vec![0u8; 240];
        r[..8].copy_from_slice(&[2, 1, 6, 0, b[4], b[5], b[6], b[7]]);
        r[16..20].copy_from_slice(&[10, 9, 9, 2]);
        r[28..44].copy_from_slice(&b[28..44]);
        r[236..240].copy_from_slice(&[99, 130, 83, 99]);
        r.extend([53, 1, kind, 54, 4, 10, 9, 9, 1, 51, 4, 0, 0, 14, 16, 1, 4, 255, 255, 255, 0, 3, 4, 10, 9, 9, 1, 255]);
        r.resize(300, 0);
        let _ = s.send_to(&r, "255.255.255.255:68");
    }
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let game = std::fs::read(&a[2]).expect("game");
    let dev = a[1].clone();
    thread::spawn(move || dhcp(dev));
    for mut c in TcpListener::bind("10.9.9.1:80").expect("http").incoming().flatten() {
        let game = game.clone();
        thread::spawn(move || {
            let mut b = [0u8; 2000];
            let n = c.read(&mut b).unwrap_or(0);
            let q = String::from_utf8_lossy(&b[..n]).into_owned();
            let path = q.split(' ').nth(1).unwrap_or("").to_string();
            let head = |code: &str, len: usize| format!("HTTP/1.1 {code}\r\nContent-Length: {len}\r\nConnection: close\r\n\r\n");
            let _ = match path.as_str() {
                "/red.sfc" | "/second.sfc" => c.write_all(head("200 OK", game.len()).as_bytes()).and_then(|_| c.write_all(&game)),
                "/old.nes" => c.write_all(b"HTTP/1.1 302 Found\r\nLocation: /page.nes\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
                "/page.nes" => c.write_all((head("200 OK", 33) + "<!DOCTYPE html><p>Not a game.</p>").as_bytes()),
                "/slow.nes" => { let _ = c.write_all(head("200 OK", 1_000_000).as_bytes()); while c.write_all(&[0; 1000]).is_ok() { thread::sleep(Duration::from_millis(200)); } Ok(()) }
                _ => c.write_all(head("404 Not Found", 0).as_bytes()),
            };
        });
    }
}
