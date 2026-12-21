//! What the Wi-Fi and Get games screens need to know: networks, web addresses and downloads. No drawing here.
use crate::systems::{System, SYSTEMS};
use std::{fs, io::Read, path::{Path, PathBuf}, process::{Child, Command, Stdio}};

pub const NET: &str = "/usr/bin/rs-net";
const NEW_WIFI: &str = "/run/wifi-new.conf";

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Security { Open, Password, Unsupported }
#[derive(Clone, PartialEq, Debug)]
pub struct Network { pub ssid: Vec<u8>, pub signal: i32, pub security: Security }

impl Network {
    pub fn name(&self) -> String { String::from_utf8_lossy(&self.ssid).chars().map(|c| if c.is_control() { '?' } else { c }).collect() }
}

/// wpa_cli writes unusual bytes in names as \xNN, \", \\, \e, \n, \r and \t.
pub fn unescape(s: &str) -> Vec<u8> {
    let (b, mut out, mut i) = (s.as_bytes(), Vec::new(), 0);
    while i < b.len() {
        if b[i] != b'\\' || i + 1 >= b.len() { out.push(b[i]); i += 1; continue; }
        i += 2;
        match b[i - 1] {
            b'x' => match s.get(i..i + 2).and_then(|h| u8::from_str_radix(h, 16).ok()) { Some(v) => { out.push(v); i += 2 } None => out.push(b'x') },
            b'e' => out.push(27), b'n' => out.push(b'\n'), b'r' => out.push(b'\r'), b't' => out.push(b'\t'),
            c => out.push(c),
        }
    }
    out
}

/// Reads "bssid / frequency / signal / flags / name" lines. Each name is listed once, strongest first.
pub fn networks(scan: &str) -> Vec<Network> {
    let mut v: Vec<Network> = Vec::new();
    for l in scan.lines() {
        let mut f = l.splitn(5, '\t');
        let (Some(signal), Some(flags), Some(name)) = (f.nth(2), f.next(), f.next()) else { continue };
        let ssid = unescape(name);
        if ssid.iter().all(|b| *b == 0) { continue; } // hidden networks have no name
        let security = if flags.contains("PSK") { Security::Password }
            else if ["WEP", "SAE", "EAP", "OWE"].iter().any(|x| flags.contains(x)) { Security::Unsupported }
            else { Security::Open };
        let n = Network { ssid, signal: signal.parse().unwrap_or(-100), security };
        match v.iter_mut().find(|o| o.ssid == n.ssid && o.security == n.security) {
            Some(o) => o.signal = o.signal.max(n.signal),
            None => v.push(n),
        }
    }
    v.sort_by_key(|n| -n.signal);
    v
}

pub fn password_ok(p: &str) -> bool {
    p.bytes().all(|b| (32..127).contains(&b)) && (8..=63).contains(&p.len()) || p.len() == 64 && p.bytes().all(|b| b.is_ascii_hexdigit())
}

/// The settings file for wpa_supplicant. `psk` is the key made from the password, so the password itself is not stored.
pub fn wifi_conf(ssid: &[u8], psk: Option<&str>) -> String {
    let hex: String = ssid.iter().map(|b| format!("{b:02x}")).collect();
    let auth = psk.map_or("key_mgmt=NONE".into(), |p| format!("key_mgmt=WPA-PSK WPA-PSK-SHA256\n\tpsk={p}"));
    format!("ctrl_interface=/run/wpa\nnetwork={{\n\tssid={hex}\n\tscan_ssid=1\n\t{auth}\n}}\n")
}

fn run(args: &[&str]) -> (i32, String) {
    match Command::new(NET).args(args).stdin(Stdio::null()).stderr(Stdio::null()).output() {
        Ok(o) => (o.status.code().unwrap_or(1), String::from_utf8_lossy(&o.stdout).into_owned()),
        Err(_) => (1, String::new()),
    }
}

fn problem(code: i32) -> String {
    match code {
        2 => "Wrong password. Check it and try again.",
        3 => "The router did not answer with an address. Try again, or restart the router.",
        4 => "Could not reach that network. Is it close enough?",
        5 => "No Wi-Fi card that RetroStick can use. A network cable works too.",
        6 => "Wi-Fi is switched off. Use the Wi-Fi switch or key on the PC.",
        _ => "The network did not work. Restart RetroStick and try again.",
    }.into()
}

pub fn scan() -> Result<Vec<Network>, String> {
    match run(&["scan"]) { (0, s) => Ok(networks(&s)), (c, _) => Err(problem(c)) }
}

/// The Wi-Fi name, if any, and the address of this PC.
pub fn status() -> (Option<Vec<u8>>, Option<String>) {
    let s = run(&["status"]).1;
    let get = |k: &str| s.lines().find_map(|l| l.strip_prefix(k));
    (get("wifi ").map(unescape), get("ip ").map(String::from))
}

/// Best effort: secure web sites refuse a PC with the wrong date.
pub fn set_clock() { run(&["clock"]); }

pub fn forget() { run(&["forget"]); }

pub fn join(ssid: &[u8], password: Option<&str>) -> Result<(), String> {
    use std::{io::Write, os::unix::{ffi::OsStrExt, fs::OpenOptionsExt}};
    let psk = match password {
        Some(p) if p.len() == 64 => Some(p.to_string()),
        Some(p) => { // reads a password only from a real terminal, so it is an argument; nobody else uses this PC
            let out = Command::new("wpa_passphrase").arg(std::ffi::OsStr::from_bytes(ssid)).arg(p).stdin(Stdio::null()).output().map_err(|e| e.to_string())?;
            let text = String::from_utf8_lossy(&out.stdout).into_owned();
            Some(text.lines().find_map(|l| l.trim().strip_prefix("psk=")).ok_or("That password cannot be used.")?.to_string())
        }
        None => None,
    };
    let _ = fs::remove_file(NEW_WIFI);
    fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(NEW_WIFI)
        .and_then(|mut f| f.write_all(wifi_conf(ssid, psk.as_deref()).as_bytes())).map_err(|e| e.to_string())?;
    match run(&["join", NEW_WIFI]) { (0, _) => Ok(()), (c, _) => Err(problem(c)) }
}

/// Games their makers give away under a free licence, grouped by console and sorted by name. The addresses name fixed
/// versions, so a later change cannot break them.
pub struct Offer { pub name: &'static str, pub about: &'static str, pub dir: &'static str, pub file: &'static str, pub url: &'static str }
macro_rules! offers { ($($n:literal, $a:literal, $d:literal, $f:literal, $u:literal;)*) => {
    &[$(Offer { name: $n, about: $a, dir: $d, file: $f, url: concat!("https://github.com/", $u) }),*] } }
pub const OFFERS: &[Offer] = offers![
    "Annalog", "explore and program machines", "nes", "Annalog.nes", "mdsteele/annalog/releases/download/v1.0.0/annalog-v1.0.0.nes";
    "Concentration Room", "find matching cards", "nes", "Concentration Room.nes", "pinobatch/croom-nes/releases/download/v0.02a/croom.nes";
    "Double Action Blaster Guys", "arcade platform game", "nes", "Double Action Blaster Guys.nes", "NovaSquirrel/DABG/releases/download/v2/dabg.nes";
    "Falling", "dodge on the way down", "nes", "Falling.nes", "xram64/falling-nes/raw/52dcb8a951200562e696dfc2aba5d4d14edd0078/falling.nes";
    "NES Runner", "endless runner", "nes", "NES Runner.nes", "zorchenhimer/nes-runner/releases/download/v1/runner.nes";
    "Nova the Squirrel", "platform game", "nes", "Nova the Squirrel.nes", "NovaSquirrel/NovaTheSquirrel/releases/download/v1.0.6a/nova.nes";
    "RHDE: Furniture Fight", "build and raid houses", "nes", "RHDE.nes", "pinobatch/rhde-nes/releases/download/v0.07/rhde.nes";
    "Thwaite", "defend a town from missiles", "nes", "Thwaite.nes", "pinobatch/thwaite-nes/releases/download/v0.04/thwaite.nes";
    "Witch n' Wiz", "puzzle platform game", "nes", "Witch n' Wiz.nes", "mhughson/mbh-A53-witchnwiz/releases/download/v1.0.0-nesdevcompo/witchnwiz_2021_02_22_nes_dev_v_1_0_0.nes";
    "Castle Platformer", "small platform game", "snes", "Castle Platformer.zip", "undisbeliever/castle_platformer/releases/download/v1.04/Castle.Platformer.v1.04.zip";
    "Space Rescue Squad", "platform game, short demo", "snes", "Space Rescue Squad.zip", "undisbeliever/space-rescue-squad/releases/download/game-jam-v1.1/Space.Rescue.Squad.Demo.v1.1.zip";
    "Dragon's Castle", "platform game", "megadrive", "Dragon's Castle.bin", "sikthehedgehog/dragon/raw/72ef51b648ee1e5bd1a7e9c6731b95f16cce7f28/witch.bin";
    "Gnome Runner", "endless runner", "megadrive", "Gnome Runner.bin", "SpectatorEx/Gnome-Runner/releases/download/1.0.1/Gnome_Runner.bin";
    "KleleAtoms", "chain reaction board game", "megadrive", "KleleAtoms.bin", "Nightwolf-47/KleleAtoms-MD/releases/download/v1.2.1/kleleatoms-md-121.bin";
    "Miniplanets", "puzzle platform game", "megadrive", "Miniplanets.bin", "sikthehedgehog/miniplanets/raw/0ac9c395289cc5d0837c96d45e61a27300e8eebc/Miniplanets%20REMIX%20Ver%20(REV04).bin";
    "Retail Clerk '89", "short adventure", "megadrive", "Retail Clerk '89.zip", "huguesjohnson/RetailClerk89/releases/download/v1.0.1/RetailClerk89_2020-09-01.zip";
    "2048", "number puzzle", "mastersystem", "2048.sms", "grz0zrg/2048-SMS/raw/f4c086d626a1cc257c35da85ca1ec24cdbcc25bc/2048.sms";
    "Sub Rescue", "save divers by submarine", "mastersystem", "Sub Rescue.zip", "haroldo-ok/sub-rescue/releases/download/v0.3/sub_rescue-0.3.zip";
    "Adjustris", "falling blocks", "gb", "Adjustris.gb", "tbsp/Adjustris/releases/download/v1.1/adjustris.gb";
    "Big2Small", "puzzle", "gb", "Big2Small.gb", "mdsteele/big2small/releases/download/v1.0.0/big2small.gb";
    "GB Corp.", "run a game company", "gb", "GB Corp.gb", "drludos/GBcorp/releases/download/1.0/gbcorp.gb";
    "Libbet and the Magic Floor", "puzzle", "gb", "Libbet and the Magic Floor.gb", "pinobatch/libbet/releases/download/v0.08/libbet.gb";
    "Max Pirate Extra Boom", "top-down action", "gb", "Max Pirate Extra Boom.gb", "MWehrstedt/MaxPirateExtra/releases/download/v1.0/maxpirateeb.gb";
    "Porklike", "dungeon crawler", "gb", "Porklike.gb", "binji/porklike.gb/releases/download/v1.0.14/porklike.gb";
    "Renegade Rush", "car combat", "gb", "Renegade Rush.gb", "QuinnPainter/Renegade-Rush/releases/download/v1.0/RenegadeRush.gb";
    "Rhythm Land", "rhythm games", "gb", "Rhythm Land.gb", "sinusoid-studios/rhythm-land/releases/download/v1.0.1/rhythm-land.gb";
    "Shock Lobster", "action", "gb", "Shock Lobster.zip", "tbsp/shock-lobster/releases/download/3/Shock.Lobster.zip";
    "Wyrmhole", "space shooter", "gb", "Wyrmhole.gb", "QuinnPainter/Wyrmhole/releases/download/1.1/Wyrmhole.gb";
    "CrossConnect", "puzzle", "gbc", "CrossConnect.gbc", "QuinnPainter/CrossConnect/releases/download/1.0/CrossConnect.gbc";
    "GBHack", "dungeon crawler", "gbc", "GBHack.gbc", "statico/gbhack/raw/e7848cd56edf51f7a6bf92d46542988ea004491c/site/gbhack.gbc";
    "Geometrix", "puzzle", "gbc", "Geometrix.gbc", "AntonioND/geometrix/raw/8f5467ec225e21d67b2e6621eabede70dc6cc8fa/geometrix.gbc";
    "Rebound", "bouncing ball game", "gbc", "Rebound.gbc", "DevEd2/Rebound/releases/download/GBCompo21-v1.4.3/Rebound.gbc";
    "uCity", "city builder", "gbc", "uCity.gbc", "AntonioND/ucity/releases/download/v1.3/ucity.gbc";
    "Blind Jump", "action adventure", "gba", "Blind Jump.gba", "evanbowman/blind-jump-portable/releases/download/2021.11.20.0/BlindJump.gba";
    "Feline", "cat platform game", "gba", "Feline.gba", "foopod/gbaGamejam2021/releases/download/day-88/feline-88.gba";
    "Skyland", "castle strategy", "gba", "Skyland.gba", "evanbowman/skyland-gba/releases/download/2022.1.7.0/Skyland.gba";
    "Solar Guard", "space action", "gba", "Solar Guard.gba", "Deft-Spade/Solar-Guard/releases/download/GBA-JAM-2021/Solar_Guard_GBA_JAM_2021.gba";
    "uCity Advance", "city builder", "gba", "uCity Advance.gba", "AntonioND/ucity-advance/releases/download/v1.0.3/ucity-advance-v1.0.3.gba";
    "Berta and the Butterflies", "catch butterflies", "atari2600", "Berta and the Butterflies.bin", "vandalton/BertaAndButterflies/releases/download/v1.00/berta-and-butterflies.v1.00.ntsc.en.bin";
    "Legendary Spear", "action", "atari2600", "Legendary Spear.bin", "DChristianson/legendary-spear/releases/download/v1.1/LegendarySpear_NTSC.bin";
];

pub fn console(dir: &str) -> &'static System { SYSTEMS.iter().find(|s| s.dir == dir).expect("console") }

/// Checks a typed web address. Gives the address to fetch, the file name, and the consoles that could run it.
pub fn parse_url(typed: &str) -> Result<(String, String, Vec<&'static System>), String> {
    let t = typed.trim();
    let url = if t.contains("://") { t.to_string() } else { format!("https://{t}") };
    let (scheme, rest) = url.split_once("://").unwrap();
    if !["http", "https"].iter().any(|s| scheme.eq_ignore_ascii_case(s)) { return Err("Only http and https addresses work.".into()); }
    let path = rest.split(['?', '#']).next().unwrap();
    let Some((host, tail)) = path.split_once('/') else { return Err("That is a web site. Enter the address of a game file.".into()) };
    if host.is_empty() || url.chars().any(|c| c.is_control() || c == ' ') { return Err("That address is not complete.".into()); }
    let name = file_name(tail.rsplit('/').next().unwrap());
    let ext = name.rsplit_once('.').map(|x| x.1.to_lowercase()).unwrap_or_default();
    // A .cue or .m3u file is only a list of other files.
    let fits: Vec<_> = SYSTEMS.iter().filter(|s| !matches!(ext.as_str(), "cue" | "m3u") && s.exts.contains(&ext.as_str())).collect();
    if fits.is_empty() { return Err("The address must end in a game file, such as game.nes or game.zip.".into()); }
    // GitHub's page about a file differs from the file by one word.
    let url = if host.eq_ignore_ascii_case("github.com") { url.replacen("/blob/", "/raw/", 1) } else { url };
    Ok((url, name, fits))
}

/// Turns the last part of an address into a safe name for the FAT32 drive.
pub fn file_name(s: &str) -> String {
    let (b, mut raw, mut i) = (s.as_bytes(), Vec::new(), 0);
    while i < b.len() {
        match (b[i], s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())) { (b'%', Some(v)) => { raw.push(v); i += 3 } (c, _) => { raw.push(c); i += 1 } }
    }
    let clean: String = String::from_utf8_lossy(&raw).chars().map(|c| if c.is_control() || "/\\:*?\"<>|\u{fffd}".contains(c) { '_' } else { c }).collect();
    let clean = clean.trim_start_matches(['.', ' ']).trim_end_matches(['.', ' ']);
    let (stem, ext) = clean.rsplit_once('.').unwrap_or((clean, ""));
    let stem: String = stem.chars().take(100).collect();
    if ext.is_empty() { stem } else { format!("{stem}.{ext}") }
}

/// A download in progress. It is written under a hidden name, so an unfinished game never shows in the menu.
pub struct Download { child: Child, part: PathBuf, head: PathBuf, dest: PathBuf }

impl Download {
    pub fn start(url: &str, dest: PathBuf) -> Result<Download, String> {
        let name = dest.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let (part, head) = (dest.with_file_name(format!(".{name}.part")), PathBuf::from("/run/download.head"));
        let _ = fs::remove_file(&head);
        let child = Command::new("curl")
            .args(["-fsSLg", "--proto", "=http,https", "--proto-redir", "=http,https", "--max-redirs", "10", "--connect-timeout", "20",
                "--speed-limit", "100", "--speed-time", "30", "--retry", "2", "--max-filesize", "4000000000", "-D"])
            .arg(&head).arg("-o").arg(&part).arg("--url").arg(url)
            .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| format!("Could not start the download: {e}"))?;
        Ok(Download { child, part, head, dest })
    }
    /// Bytes so far, and the full size if the web site told it.
    pub fn progress(&self) -> (u64, Option<u64>) {
        (fs::metadata(&self.part).map_or(0, |m| m.len()), fs::read(&self.head).ok().and_then(|h| content_length(&String::from_utf8_lossy(&h))))
    }
    /// None while it runs. The finished file gets its real name only if it looks like a game.
    pub fn finished(&mut self) -> Option<Result<(), String>> {
        let code = match self.child.try_wait() { Ok(None) => return None, Ok(Some(s)) => s.code().unwrap_or(-1), Err(_) => -1 };
        let r = if code != 0 { Err(curl_problem(code)) } else if !fs::metadata(&self.part).is_ok_and(|m| m.len() > 0) { Err("The file is empty.".into()) }
            else if is_web_page(&self.part) { Err("That address is a web page, not a game file.".into()) }
            else { fs::File::open(&self.part).and_then(|f| f.sync_all()).and_then(|_| fs::rename(&self.part, &self.dest)).map_err(|e| format!("Could not save the game: {e}")) };
        Some(r)
    }
}
impl Drop for Download {
    fn drop(&mut self) { let _ = self.child.kill(); let _ = self.child.wait(); let _ = fs::remove_file(&self.part); let _ = fs::remove_file(&self.head); }
}

/// The size in the last answer; earlier ones are redirects.
fn content_length(head: &str) -> Option<u64> {
    let last = head.rfind("HTTP/").map_or(head, |i| &head[i..]);
    last.lines().filter_map(|l| l.split_once(':')).find(|(k, _)| k.eq_ignore_ascii_case("content-length")).and_then(|(_, v)| v.trim().parse().ok())
}

fn curl_problem(code: i32) -> String {
    match code {
        6 => "That web site was not found. Check the address and the network.".into(),
        7 => "The web site did not answer.".into(),
        22 => "The web site does not have that file, or does not give it out.".into(),
        23 => "Could not write the file. Is the drive full?".into(),
        28 => "The download was too slow and stopped. Try again.".into(),
        35 | 60 => "No secure connection to that web site.".into(),
        63 => "The file is too big for this drive.".into(),
        c => format!("The download failed (curl error {c})."),
    }
}

fn is_web_page(p: &Path) -> bool {
    let mut b = Vec::new();
    let _ = fs::File::open(p).map(|f| f.take(256).read_to_end(&mut b));
    let s = String::from_utf8_lossy(&b).trim_start_matches(['\u{feff}', ' ', '\r', '\n', '\t']).to_lowercase();
    ["<!doctype", "<html", "<?xml", "<!--"].iter().any(|t| s.starts_with(t))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_networks() {
        let s = "aa\t2412\t-70\t[WPA2-PSK-CCMP][ESS]\tHome\nbb\t5180\t-40\t[WPA2-PSK-CCMP][ESS]\tHome\ncc\t2412\t-50\t[ESS]\tCaf\\xc3\\xa9 \\\"1\\\"\n\
                 dd\t2412\t-30\t[ESS]\t\nee\t2412\t-60\t[WPA2-SAE-CCMP][ESS]\tNew\nff\t2412\t-61\t[WPA2-PSK+SAE-CCMP][ESS]\tBoth\ngg\t2412\t-62\t[WEP][ESS]\tOld\nbroken";
        let n = networks(s);
        let v: Vec<_> = n.iter().map(|n| (n.name(), n.signal, n.security)).collect();
        use Security::*;
        assert_eq!(v, [("Home".into(), -40, Password), ("Café \"1\"".into(), -50, Open), ("New".into(), -60, Unsupported), ("Both".into(), -61, Password), ("Old".into(), -62, Unsupported)]);
        assert_eq!(unescape("a\\\\b\\x"), b"a\\bx");
    }
    #[test]
    fn writes_settings() {
        let c = wifi_conf("a\"\n}".as_bytes(), Some("00ff"));
        assert!(c.contains("ssid=61220a7d\n") && c.contains("psk=00ff\n"));
        assert!(wifi_conf(b"x", None).contains("key_mgmt=NONE"));
        assert!(password_ok("12345678") && !password_ok("1234567") && !password_ok("pässword1") && password_ok(&"a".repeat(64)) && !password_ok(&"x".repeat(64)));
    }
    #[test]
    fn reads_addresses() {
        let p = |u: &str| parse_url(u).map(|(u, n, s)| (u, n, s.iter().map(|s| s.dir).collect::<Vec<_>>()));
        assert_eq!(p("example.org/a/My%20Game.NES?x=1").unwrap(), ("https://example.org/a/My%20Game.NES?x=1".into(), "My Game.NES".into(), vec!["nes"]));
        assert_eq!(p("https://github.com/a/b/blob/main/witch.bin").unwrap().0, "https://github.com/a/b/raw/main/witch.bin");
        assert_eq!(p("http://x/g.bin").unwrap().2, ["megadrive", "atari2600"]);
        for bad in ["", "https://", "example.org", "example.org/", "ftp://x/a.nes", "file:///roms/a.nes", "x/a.exe.txt", "x/a.cue", "http:///a.nes", "x/a b.nes"] { assert!(parse_url(bad).is_err(), "{bad}"); }
    }
    #[test]
    fn makes_safe_names() {
        assert_eq!(file_name("..%2F..%2Fetc%2Fpasswd.nes"), "_.._etc_passwd.nes");
        assert_eq!(file_name("a%3Ab%00%zz.gb"), "a_b_%zz.gb");
        assert_eq!(file_name(&format!("{}.nes", "a".repeat(300))).len(), 104);
    }
    #[test]
    fn offers_are_valid() {
        for o in OFFERS {
            let (url, _, fits) = parse_url(o.url).unwrap();
            assert_eq!(url, o.url);
            assert!(fits.iter().any(|s| s.dir == o.dir) && file_name(o.file) == o.file, "{}", o.name);
        }
        let place = |o: &Offer| (SYSTEMS.iter().position(|s| s.dir == o.dir), o.name.to_lowercase());
        assert!(OFFERS.windows(2).all(|w| place(&w[0]) < place(&w[1])), "grouped, sorted, none twice");
    }
    #[test]
    fn reads_sizes() {
        assert_eq!(content_length("HTTP/1.1 302 Found\r\nContent-Length: 0\r\n\r\nHTTP/2 200\r\ncontent-length: 262160\r\n\r\n"), Some(262160));
        assert_eq!(content_length("HTTP/1.1 302 Found\r\nContent-Length: 5\r\n\r\nHTTP/2 200\r\n\r\n"), None);
    }
}
