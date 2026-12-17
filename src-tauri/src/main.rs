// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    #[cfg(target_os = "linux")]
    if std::env::var_os("GDK_BACKEND").is_none() {
        // Wayland/GNOME ignores always_on_top for native clients; use XWayland so pinning stays in front.
        std::env::set_var("GDK_BACKEND", "x11");
    }

    cybage_tracker_lib::run()
}
