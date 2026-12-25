// Prevents an extra console window on Windows in release builds. DO NOT REMOVE.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Claude Code runs us as its hook relay: hand the event over and exit,
    // without starting the app.
    match std::env::args().nth(1).as_deref() {
        Some("--agent-hook") => glowtune_lib::agent_hook::main(),
        // Your own AI telling the notch what it's doing.
        Some("--agent") => glowtune_lib::agent_hook::own_main(),
        // The song listener, apart from the app (see `media_source::apart`).
        #[cfg(windows)]
        Some(glowtune_lib::MEDIA_ARG) => media_source::serve_apart(),
        _ => {}
    }
    glowtune_lib::run()
}
