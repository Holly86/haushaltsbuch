// Unter Windows kein zusätzliches Konsolenfenster im fertigen Programm.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    haushaltsbuch_lib::starten();
}
