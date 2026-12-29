#![cfg_attr(windows, windows_subsystem = "windows")]

use speeders_audio::Audio;
use speeders::session::Session;
use speeders::settings::{Store, folder};
use speeders::update::Updates;
use speeders::window::App;
use speeders::NAME;
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};

fn main() {
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |facts| {
        write_problem(&format!("{facts}\n{}", std::backtrace::Backtrace::force_capture()));
        usual(facts);
    }));
    let mut session = Session::new(Store::usual(), Audio::new());
    session.updates = Updates::start(session.settings.skipped_version.clone());
    let mut app = App::new(session);
    app.starts_full_screen = std::env::args().any(|a| a == "--full-screen");
    if let Err(problem) = app.run() {
        write_problem(&problem);
        show(&format!("{problem}\n\nInstall the newest driver for your graphics card, and then start the game again."));
        std::process::exit(1);
    }
}

/// Keeps the problems of the last bad run in a file, because a program with a window has no place for its messages.
fn write_problem(text: &str) {
    static IS_OPEN: AtomicBool = AtomicBool::new(false);
    let is_first = !IS_OPEN.swap(true, Ordering::Relaxed);
    let _ = std::fs::create_dir_all(folder());
    let file = std::fs::OpenOptions::new().create(true).write(true).truncate(is_first).append(!is_first).open(folder().join("last-problem.txt"));
    if let Ok(mut file) = file {
        let _ = writeln!(file, "{NAME} {} on {}\n{text}\n", env!("CARGO_PKG_VERSION"), std::env::consts::OS);
    }
}

#[cfg(windows)]
fn show(text: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW};
    let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let text = wide(&format!("The game cannot start.\n\n{text}"));
    unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), wide(NAME).as_ptr(), MB_ICONERROR) };
}

#[cfg(target_os = "macos")]
fn show(text: &str) {
    speeders::mac::alert(text);
}

#[cfg(not(any(windows, target_os = "macos")))]
fn show(text: &str) {
    eprintln!("The game cannot start.\n\n{text}");
}
