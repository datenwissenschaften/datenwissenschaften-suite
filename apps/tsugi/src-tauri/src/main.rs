// No console window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    suite_i18n::follow_windows(include_str!("../../de.json"));
    // Flow Launcher starts Tsugi with a JSON request and reads the answer; no window then.
    match std::env::args().nth(1).filter(|a| a.starts_with('{')) {
        Some(request) => println!("{}", tsugi_lib::flow(&request)),
        None => tsugi_lib::run(),
    }
}
