// No console window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    suite_i18n::follow_windows(include_str!("../../de.json"));
    yagura_lib::run()
}
