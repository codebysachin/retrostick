//! Which consoles exist, where their ROMs live and which core runs them.
use std::path::{Path, PathBuf};

pub struct System {
    pub dir: &'static str,
    pub name: &'static str,
    pub core: &'static str,
    pub exts: &'static [&'static str],
    pub color: u32,
}

macro_rules! sys {
    ($d:literal, $n:literal, $c:literal, $col:literal, [$($e:literal),*]) => {
        System { dir: $d, name: $n, core: $c, color: $col, exts: &[$($e),*] }
    };
}

pub const SYSTEMS: &[System] = &[
    sys!("nes", "Nintendo NES", "fceumm", 0xE4474B, ["nes", "unf", "fds", "zip"]),
    sys!("snes", "Super Nintendo", "snes9x2010", 0x8E7CE8, ["sfc", "smc", "fig", "swc", "zip"]),
    sys!("megadrive", "Sega Mega Drive / Genesis", "genesis_plus_gx", 0x3B8EEA, ["md", "gen", "smd", "bin", "zip"]),
    sys!("segacd", "Sega Mega-CD", "genesis_plus_gx", 0x3B8EEA, ["cue", "chd", "m3u"]),
    sys!("mastersystem", "Sega Master System", "genesis_plus_gx", 0xE4664B, ["sms", "zip"]),
    sys!("gamegear", "Sega Game Gear", "genesis_plus_gx", 0x33B3A6, ["gg", "zip"]),
    sys!("gb", "Game Boy", "gambatte", 0x8FB339, ["gb", "zip"]),
    sys!("gbc", "Game Boy Color", "gambatte", 0xD8A31A, ["gbc", "gb", "zip"]),
    sys!("gba", "Game Boy Advance", "mgba", 0x7A6FF0, ["gba", "zip"]),
    sys!("psx", "PlayStation", "pcsx_rearmed", 0x9AA5B1, ["cue", "chd", "pbp", "m3u", "iso", "img", "exe"]),
    sys!("arcade", "Arcade (MAME 2003-Plus)", "mame2003_plus", 0xF08A24, ["zip"]),
    sys!("atari2600", "Atari 2600", "stella2014", 0xC9743A, ["a26", "bin", "zip"]),
    sys!("atari7800", "Atari 7800", "prosystem", 0xC9743A, ["a78", "zip"]),
    sys!("lynx", "Atari Lynx", "handy", 0xC9743A, ["lnx", "zip"]),
    sys!("ngp", "Neo Geo Pocket", "mednafen_ngp", 0x4FB0C6, ["ngp", "ngc", "zip"]),
    sys!("wonderswan", "WonderSwan", "mednafen_wswan", 0x5AA9E6, ["ws", "wsc", "zip"]),
];

#[derive(Clone, Debug, PartialEq)]
pub struct Game {
    pub title: String,
    pub path: Option<PathBuf>, // None = core that needs no ROM
    pub core: String,
}

pub fn title_of(p: &Path) -> String {
    let s = p.file_stem().unwrap_or_default().to_string_lossy().replace('_', " ");
    // Drop the "(USA) [!]" style tags, unless nothing would be left.
    let cut = s.find(['(', '[']).map(|i| s[..i].trim()).unwrap_or(s.trim());
    if cut.is_empty() { s.trim().to_string() } else { cut.to_string() }
}

/// Games of one system, sub-folders included. A .cue/.m3u hides the files it lists.
pub fn scan(root: &Path, sys: &System) -> Vec<Game> {
    let mut files = Vec::new();
    walk(&root.join(sys.dir), 0, &mut files);
    let ext = |p: &Path| p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let mut hidden: Vec<PathBuf> = Vec::new();
    for f in files.iter().filter(|f| matches!(ext(f).as_str(), "cue" | "m3u")) {
        let text = String::from_utf8_lossy(&std::fs::read(f).unwrap_or_default()).into_owned();
        let dir = f.parent().unwrap_or(root);
        for line in text.lines().map(str::trim) {
            let name = if ext(f) == "m3u" { Some(line) } else { line.split('"').nth(1) };
            if let Some(n) = name.filter(|n| !n.is_empty() && !n.starts_with('#')) {
                hidden.push(dir.join(n));
            }
        }
    }
    let mut games: Vec<Game> = files
        .into_iter()
        .filter(|f| sys.exts.contains(&ext(f).as_str()) && !hidden.contains(f))
        .map(|f| Game { title: title_of(&f), path: Some(f), core: sys.core.into() })
        .collect();
    games.sort_by_key(|g| (g.title.to_lowercase(), g.path.clone()));
    games
}

fn walk(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    if depth > 4 { return; }
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        // macOS leaves ._files and .Trashes behind on USB drives.
        if e.file_name().to_string_lossy().starts_with('.') { continue; }
        if p.is_dir() { walk(&p, depth + 1, out) } else { out.push(p) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn tmp(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("rs-{n}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn titles() {
        assert_eq!(title_of(Path::new("/x/Super_Game (USA) [!].nes")), "Super Game");
        assert_eq!(title_of(Path::new("(proto).nes")), "(proto)");
    }

    #[test]
    fn filters_and_sorts() {
        let d = tmp("sort");
        fs::create_dir_all(d.join("nes/sub")).unwrap();
        for f in ["nes/b.NES", "nes/sub/A.nes", "nes/._b.nes", "nes/readme.txt"] { fs::write(d.join(f), "").unwrap(); }
        let t: Vec<_> = scan(&d, &SYSTEMS[0]).into_iter().map(|g| g.title).collect();
        assert_eq!(t, ["A", "b"]);
    }

    #[test]
    fn playlists_hide_their_discs() {
        let d = tmp("m3u");
        fs::create_dir_all(d.join("psx")).unwrap();
        fs::write(d.join("psx/G.m3u"), "G1.cue\r\nG2.cue\r\n").unwrap();
        fs::write(d.join("psx/G1.cue"), "FILE \"G1.img\" BINARY").unwrap();
        fs::write(d.join("psx/G2.cue"), "").unwrap();
        fs::write(d.join("psx/G1.img"), "").unwrap();
        let s = SYSTEMS.iter().find(|s| s.dir == "psx").unwrap();
        assert_eq!(scan(&d, s).len(), 1);
    }

    #[test]
    fn missing_folder_is_empty() {
        assert!(scan(Path::new("/nope"), &SYSTEMS[0]).is_empty());
    }
}
