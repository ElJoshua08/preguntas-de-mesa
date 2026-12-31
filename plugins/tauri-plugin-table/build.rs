const COMMANDS: &[&str] = &[
    "voice_status",
    "speak",
    "hush",
    "keep_screen_on",
    "dark_bars",
    "register_listener",
    "remove_listener",
];

fn main() {
    tauri_plugin::Builder::new(COMMANDS)
        .android_path("android")
        .build();
}
