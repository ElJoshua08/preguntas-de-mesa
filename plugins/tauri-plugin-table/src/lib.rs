//! What a phone lying on the table needs from Android: a voice that reports each word as it says it,
//! and a screen that stays on. The commands live in Kotlin; Tauri forwards them from the interface.

use tauri::Runtime;
use tauri::plugin::{Builder, TauriPlugin};

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("table")
        .setup(|_app, _api| {
            #[cfg(target_os = "android")]
            _api.register_android_plugin("app.preguntasdemesa.table", "TablePlugin")?;
            Ok(())
        })
        .build()
}
