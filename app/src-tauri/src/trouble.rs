//! A small file of what went wrong, so a crash leaves a trace.
//!
//! `trouble.txt` in the app's log folder, on this PC only: the time, our version,
//! and where in our code it happened. Never a message, a song or a path of yours.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Start over beyond this size.
const MOST: u64 = 64 * 1024;

static FILE: OnceLock<PathBuf> = OnceLock::new();

pub fn keep_in(dir: PathBuf) {
    let _ = FILE.set(dir.join("trouble.txt"));
}

/// Notes the thread and the place of every panic. A release build ends right
/// after, so this is the only trace of it.
pub fn watch_panics() {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current();
        let place = info
            .location()
            .map_or("?".into(), |l| format!("{}:{}", l.file(), l.line()));
        // Not the message: it can quote a song title.
        note(&format!(
            "panic in {} at {place}",
            thread.name().unwrap_or("?")
        ));
        before(info);
    }));
}

pub fn note(what: &str) {
    tracing::warn!("{what}");
    if let Some(file) = FILE.get() {
        write(file, what);
    }
}

fn write(file: &Path, what: &str) {
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let full = std::fs::metadata(file).is_ok_and(|m| m.len() > MOST);
    let opened = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .append(!full)
        .truncate(full)
        .open(file);
    if let Ok(mut f) = opened {
        let _ = writeln!(
            f,
            "{} UTC  {}  {what}",
            crate::agents::stamp(),
            env!("CARGO_PKG_VERSION")
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_are_added_until_the_file_is_full() {
        let dir = std::env::temp_dir().join(format!("glowtune-trouble-{}", std::process::id()));
        let file = dir.join("trouble.txt");
        write(&file, "one");
        write(&file, "two");
        let text = std::fs::read_to_string(&file).unwrap();
        assert_eq!(text.lines().count(), 2);
        assert!(text.ends_with("two\n"));
        std::fs::write(&file, vec![b'x'; MOST as usize + 1]).unwrap();
        write(&file, "three");
        let text = std::fs::read_to_string(&file).unwrap();
        assert_eq!(text.lines().count(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }
}
