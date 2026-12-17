// Windows'ta yayın derlemesi ayrıca bir konsol penceresi açmasın.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    mahzen_lib::run();
}
