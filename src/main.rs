// A release build opens its own window, so Windows must not attach a console to it.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod rules;
mod ui;

fn main() {
    ui::run()
}
