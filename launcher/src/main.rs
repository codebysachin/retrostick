mod hw;
mod keys;
mod logo;
mod net;
mod netui;
mod systems;
mod ui;

use std::{path::{Path, PathBuf}, process::Command, time::{Duration, Instant}};
use keys::Keys;
use systems::Game;
use ui::{Action, Canvas, Text, Ui};

const CORES: &str = "/usr/lib/libretro";
const ROMS: &str = "/roms";
const KEYS: &str = "/roms/config/keys.cfg";
/// run-game uses the low lag settings unless this file exists.
const LAG_OFF: &str = "/roms/config/low-lag-off";

fn core_path(core: &str) -> PathBuf { Path::new(CORES).join(format!("{core}_libretro.so")) }

fn builtin() -> Vec<Game> {
    [("2048", "2048"), ("Mr. Boom (Bomberman-style, 1-8 players)", "mrboom")].iter()
        .filter(|(_, c)| core_path(c).exists())
        .map(|(t, c)| Game { title: t.to_string(), path: None, core: c.to_string() })
        .collect()
}

/// Runs a game and reports a message if it did not start properly.
fn play(g: &Game) -> Option<String> {
    let core = core_path(&g.core);
    if !core.exists() { return Some(format!("The {} emulator is missing from this build", g.core)); }
    let start = Instant::now();
    let mut c = Command::new("/usr/bin/run-game");
    c.arg(&core);
    if let Some(p) = &g.path { c.arg(p); }
    match c.status() {
        Err(e) => Some(format!("Could not start the emulator: {e}")),
        Ok(s) if !s.success() => Some(format!("{} stopped with an error. Details: logs/game.log on the ROMS drive", g.title)),
        Ok(_) if start.elapsed() < Duration::from_secs(2) => Some(format!("{} closed straight away. Is the ROM or BIOS file OK?", g.title)),
        Ok(_) => None,
    }
}

fn save_keys(ui: &mut Ui) {
    if let Err(e) = ui.keys.save(Path::new(KEYS)) { ui.message = Some(format!("Could not save the keys: {e}")); }
}

fn new_ui(keys: Keys) -> Ui {
    let mut ui = Ui::new(ui::sections(Path::new(ROMS), builtin()), keys);
    ui.low_lag = !Path::new(LAG_OFF).exists();
    ui
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut text = Text::new();
    // launcher --screenshot out.ppm WxH romdir [keys]   draws one frame without any hardware
    if args.get(1).map(String::as_str) == Some("--screenshot") {
        let (w, h) = args[3].split_once('x').expect("WxH");
        let mut cv = Canvas::new(w.parse().unwrap(), h.parse().unwrap());
        let mut u = Ui::new(ui::sections(Path::new(&args[4]), builtin()), Keys::default());
        for k in args.get(5).map_or("", |s| s).chars() {
            u.key(match k { 'd' => ui::Key::Down, 'u' => ui::Key::Up, 'b' => ui::Key::Back, _ => ui::Key::Ok });
        }
        u.draw(&mut cv, &mut text);
        let mut out = format!("P6\n{w} {h}\n255\n").into_bytes();
        for p in &cv.px { out.extend([(p >> 16) as u8, (p >> 8) as u8, *p as u8]); }
        std::fs::write(&args[2], out).expect("write screenshot");
        return;
    }

    // launcher --splash TEXT   the logo with a line of text; it stays on screen after this program ends
    if args.get(1).map(String::as_str) == Some("--splash") {
        let Ok(mut screen) = hw::Screen::open() else { std::process::exit(1) };
        hw::console_graphics(true);
        let (w, h) = screen.size();
        let mut cv = Canvas::new(w, h);
        logo::splash(&mut cv, &mut text, args.get(2).map_or("", |s| s));
        screen.show(&cv);
        return;
    }
    // launcher --text   gives the screen back to the text console
    if args.get(1).map(String::as_str) == Some("--text") { return hw::console_graphics(false); }

    let mut ui = new_ui(Keys::load(Path::new(KEYS)));
    // Written on every start, so games always use what the Controls screen shows.
    if let Err(e) = ui.keys.save(Path::new(KEYS)) { eprintln!("launcher: could not save the keys: {e}"); }
    loop {
        let mut screen = match hw::Screen::open() {
            Ok(s) => s,
            Err(e) => { eprintln!("launcher: no usable screen: {e}"); std::process::exit(1) }
        };
        hw::console_graphics(true);
        let mut input = hw::Input::new();
        let (w, h) = screen.size();
        let mut cv = Canvas::new(w, h);
        let game = loop {
            ui.draw(&mut cv, &mut text);
            screen.show(&cv);
            match ui.key(input.next()) {
                Action::None => {}
                Action::Play(g) => break g,
                Action::Rescan => ui = new_ui(ui.keys),
                Action::SetKey(button) => {
                    ui.waiting = Some(button);
                    ui.draw(&mut cv, &mut text);
                    screen.show(&cv);
                    let code = input.capture();
                    ui.waiting = None;
                    match code {
                        Some(c) if Keys::usable(c) => { ui.keys.set(button, c); save_keys(&mut ui); }
                        Some(_) => ui.message = Some("That key cannot be used here. Pick another one.".into()),
                        None => {}
                    }
                }
                Action::SaveKeys => save_keys(&mut ui),
                Action::LowLag => {
                    let done = if ui.low_lag { std::fs::write(LAG_OFF, "") } else { std::fs::remove_file(LAG_OFF) };
                    match done { Ok(()) => ui.low_lag = !ui.low_lag, Err(e) => ui.message = Some(format!("Could not save the setting: {e}")) }
                }
                Action::Wifi => netui::Term { screen: &mut screen, cv: &mut cv, text: &mut text, input: &mut input }.wifi(),
                Action::GetGames => {
                    let mut term = netui::Term { screen: &mut screen, cv: &mut cv, text: &mut text, input: &mut input };
                    if term.get_games(Path::new(ROMS)) { ui = new_ui(ui.keys); }
                }
                a => {
                    let _ = Command::new("/usr/bin/rs-halt").arg(if a == Action::Reboot { "reboot" } else { "poweroff" }).status();
                }
            }
        };
        // Let go of the screen and controllers while the emulator owns them.
        drop((input, screen));
        ui.message = play(&game);
    }
}
