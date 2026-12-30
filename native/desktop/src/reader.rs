#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    tora_desktop::launch(tora_desktop::Mode::Reader);
}
