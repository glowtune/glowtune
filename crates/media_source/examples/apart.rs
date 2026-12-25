//! The listener in its helper process, with the time of every event:
//!
//! `cargo run -p media_source --example apart` and end the helper (the child
//! process with `--media`) by hand to see a new one take over quietly.

#[cfg(windows)]
fn main() {
    if std::env::args().nth(1).as_deref() == Some("--media") {
        // APART_CRASH=1: a real crash after 4 s, through Windows Error Reporting.
        if std::env::var_os("APART_CRASH").is_some() {
            std::thread::spawn(|| {
                std::thread::sleep(std::time::Duration::from_secs(4));
                std::process::abort()
            });
        }
        media_source::serve_apart();
    }
    let started = std::time::Instant::now();
    let (_watcher, events) = media_source::MediaWatcher::start_apart("--media", move |code| {
        println!(
            "{:7.2} helper ended: {code:?}",
            started.elapsed().as_secs_f32()
        );
    })
    .expect("media watcher");
    for event in events {
        // Kinds only: no song names on screen.
        let kind = format!("{event:?}");
        let kind = kind.split('(').next().unwrap_or_default();
        println!("{:7.2} {kind}", started.elapsed().as_secs_f32());
    }
}

#[cfg(not(windows))]
fn main() {}
