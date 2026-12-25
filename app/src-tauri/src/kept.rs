//! What the notch keeps that isn't a file yet: a picture, a link or some text
//! dragged out of a browser (or anything a program only made for the drag).
//!
//! ```text
//!  picture's bytes ─► kept\<id>\Desk lamp.jpg
//!  link            ─► kept\<id>\The buying guide.url   (an ordinary shortcut)
//!  text            ─► kept\<id>\A desk lamp should….txt
//! ```
//! Each becomes an ordinary file, in a folder of its own, so the Files tab
//! (shelf.rs) treats it like any other: only its path is on the list. A folder
//! each, because an AI asked about one may read the folder it's in. Taking one
//! off the list deletes it; files that aren't ours are never touched. Neither
//! names nor contents are logged.

use std::io::Read;
use std::path::{Path, PathBuf};

/// The biggest picture (or file made only for the drag) we keep a copy of.
pub const MAX_BYTES: usize = 48 * 1024 * 1024;
/// The longest text kept, characters.
const MAX_TEXT: usize = 200_000;
const MAX_URL: usize = 4000;
/// The longest name we give, characters.
const MAX_NAME: usize = 60;
/// How much of a kept text its card shows, characters.
const PEEK: usize = 120;

/// Our own folder.
pub struct Own(PathBuf);

/// A kept link or text, for its card.
#[derive(Debug, PartialEq)]
pub enum Said {
    Link(String),
    Text(String),
}

impl Own {
    pub fn new(root: PathBuf) -> Self {
        Self(root)
    }

    /// A new folder with one file in it; its path.
    fn put(&self, name: &str, write: impl FnOnce(&Path) -> std::io::Result<()>) -> Option<String> {
        let go = || -> std::io::Result<String> {
            std::fs::create_dir_all(&self.0)?;
            let mut id = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_millis());
            let dir = loop {
                let dir = self.0.join(id.to_string());
                match std::fs::create_dir(&dir) {
                    Ok(()) => break dir,
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => id += 1,
                    Err(e) => return Err(e),
                }
            };
            let file = dir.join(name);
            if let Err(e) = write(&file) {
                let _ = std::fs::remove_file(&file);
                let _ = std::fs::remove_dir(&dir);
                return Err(e);
            }
            Ok(real(&file).to_string_lossy().into_owned())
        };
        go().map_err(|e| tracing::warn!("files tab: could not keep it: {}", e.kind()))
            .ok()
    }

    /// A picture's bytes; None if they aren't one.
    pub fn picture(&self, name: &str, bytes: &[u8]) -> Option<String> {
        let ext = picture_kind(bytes)?;
        if bytes.len() > MAX_BYTES {
            return None;
        }
        let stem = Path::new(name).file_stem().unwrap_or_default();
        let name = tidy(&stem.to_string_lossy(), "Picture");
        self.put(&format!("{name}.{ext}"), |p| std::fs::write(p, bytes))
    }

    pub fn text(&self, text: &str) -> Option<String> {
        let text: String = text.trim().chars().take(MAX_TEXT).collect();
        if text.is_empty() {
            return None;
        }
        let first: String = text.lines().next().unwrap_or_default().into();
        self.put(&format!("{}.txt", tidy(&first, "Text")), |p| {
            std::fs::write(p, &text)
        })
    }

    /// Web links only, as the shortcut file Windows makes for one.
    pub fn link(&self, url: &str, title: &str) -> Option<String> {
        let url = web(url)?;
        let place = format!(
            "{}{}",
            url.host_str()?.trim_start_matches("www."),
            url.path().trim_end_matches('/')
        );
        let title = if title.trim().is_empty() || title.contains("://") {
            &place
        } else {
            title
        };
        self.put(&format!("{}.url", tidy(title, "Link")), |p| {
            std::fs::write(p, format!("[InternetShortcut]\r\nURL={url}\r\n"))
        })
    }

    /// A copy of a file in Windows' temporary folder: a program made it for the
    /// drag, and it's gone soon. Any other path comes back as it is.
    pub fn lasting(&self, path: String) -> String {
        let p = Path::new(&path);
        let temp = real(&std::env::temp_dir());
        let fleeting = real(p).starts_with(&temp) && !real(p).starts_with(real(&self.0));
        let small = std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() <= MAX_BYTES as u64);
        if !fleeting || !small {
            return path;
        }
        let name = p.file_name().unwrap_or_default().to_string_lossy();
        self.put(&tidy(&name, "File"), |to| std::fs::copy(p, to).map(|_| ()))
            .unwrap_or(path)
    }

    /// Whether we made this file: `<our folder>\<id>\<name>`, nothing else.
    fn made(&self, path: &Path) -> bool {
        let Some(dir) = path.parent() else {
            return false;
        };
        let id = dir.file_name().and_then(|n| n.to_str()).unwrap_or("");
        !id.is_empty()
            && id.bytes().all(|b| b.is_ascii_digit())
            && path.file_name().is_some()
            && dir
                .parent()
                .is_some_and(|root| root == self.0 || root == real(&self.0))
    }

    /// Deletes a kept thing of ours. Any other path: nothing happens.
    pub fn forget(&self, path: &str) {
        let path = Path::new(path);
        if self.made(path) {
            let _ = std::fs::remove_file(path);
            // Only if that left it empty.
            if let Some(dir) = path.parent() {
                let _ = std::fs::remove_dir(dir);
            }
        }
    }

    /// The link, or the start of the text, in a kept thing of ours. (Your own
    /// files are never opened for this.)
    pub fn said(&self, path: &str) -> Option<Said> {
        match self.whole(path, 4 * (PEEK + MAX_URL) as u64)? {
            Said::Text(t) => Some(Said::Text(t.chars().take(PEEK).collect())),
            link => Some(link),
        }
    }

    /// The same with all of the text, to paste it somewhere.
    pub fn all(&self, path: &str) -> Option<String> {
        match self.whole(path, 4 * MAX_TEXT as u64)? {
            Said::Text(t) | Said::Link(t) => Some(t),
        }
    }

    fn whole(&self, path: &str, most: u64) -> Option<Said> {
        let p = Path::new(path);
        let ext = p.extension()?.to_str()?;
        if !self.made(p) || !matches!(ext, "url" | "txt") {
            return None;
        }
        let mut bytes = Vec::new();
        std::fs::File::open(p)
            .ok()?
            .take(most)
            .read_to_end(&mut bytes)
            .ok()?;
        let text = String::from_utf8_lossy(&bytes);
        if ext == "txt" {
            return Some(Said::Text(text.into_owned()));
        }
        let url = text.lines().find_map(|l| l.strip_prefix("URL="))?;
        Some(Said::Link(web(url)?.to_string()))
    }
}

/// A web address, tidied (no line breaks can hide in it).
fn web(url: &str) -> Option<reqwest::Url> {
    let url = url.trim();
    if url.len() > MAX_URL || url.chars().any(char::is_control) {
        return None;
    }
    let url = reqwest::Url::parse(url).ok()?;
    (matches!(url.scheme(), "http" | "https") && url.host_str().is_some()).then_some(url)
}

/// The path other programs know it by (a Store app's own folders are kept
/// elsewhere), without the `\\?\` some of them don't understand.
fn real(p: &Path) -> PathBuf {
    let Ok(full) = std::fs::canonicalize(p) else {
        return p.to_path_buf();
    };
    match full.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
        Some(short) if !short.starts_with("UNC\\") => PathBuf::from(short),
        _ => full,
    }
}

/// A picture's file ending, from its first bytes (never from what it's called).
fn picture_kind(b: &[u8]) -> Option<&'static str> {
    match b {
        [0x89, b'P', b'N', b'G', ..] => Some("png"),
        [0xFF, 0xD8, 0xFF, ..] => Some("jpg"),
        [b'G', b'I', b'F', b'8', ..] => Some("gif"),
        [b'B', b'M', ..] if b.len() > 54 => Some("bmp"),
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => Some("webp"),
        [_, _, _, _, b'f', b't', b'y', b'p', b'a', b'v', b'i', ..] => Some("avif"),
        _ => None,
    }
}

/// Something Windows takes as a file name.
fn tidy(name: &str, or: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| {
            if c.is_control() || r#"<>:"/\|?*"#.contains(c) {
                ' '
            } else {
                c
            }
        })
        .collect();
    let words = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    // A long name keeps its ending, if it has one.
    let (stem, ext) = match words.rsplit_once('.') {
        Some((s, e)) if !e.is_empty() && e.len() <= 5 && !e.contains(' ') => {
            (s.to_string(), format!(".{e}"))
        }
        _ => (words.clone(), String::new()),
    };
    let stem: String = stem.chars().take(MAX_NAME).collect();
    let out = format!("{}{ext}", stem.trim())
        .trim_matches([' ', '.'])
        .to_string();
    let first = out.split('.').next().unwrap_or("").to_ascii_uppercase();
    let taken = matches!(first.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (first.len() == 4
            && (first.starts_with("COM") || first.starts_with("LPT"))
            && first.ends_with(|c: char| c.is_ascii_digit()));
    if out.is_empty() || taken {
        or.to_string()
    } else {
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 13, 10, 26, 10, 0];

    fn own(name: &str) -> (Own, PathBuf) {
        let dir = std::env::temp_dir().join(format!("glowtune-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        (Own::new(dir.join("kept")), dir)
    }

    #[test]
    fn a_picture_a_link_and_text_become_files_of_their_own() {
        let (own, dir) = own("kinds");
        let pic = own.picture("Desk lamp.php", PNG).unwrap();
        assert!(pic.ends_with("Desk lamp.png"), "named by what it is");
        assert_eq!(std::fs::read(&pic).unwrap(), PNG);
        assert!(own.picture("page.png", b"<html>").is_none());

        let link = own
            .link("https://lamps.example/guide?a=1", "The: guide")
            .unwrap();
        assert!(link.ends_with("The guide.url"));
        assert_eq!(
            own.said(&link),
            Some(Said::Link("https://lamps.example/guide?a=1".into()))
        );

        let long = "A desk lamp ".repeat(40);
        let text = own.text(&long).unwrap();
        let Some(Said::Text(start)) = own.said(&text) else {
            panic!("no text")
        };
        assert_eq!(start.chars().count(), PEEK);
        assert_eq!(own.all(&text).unwrap(), long.trim());
        assert!(own.text("  \n ").is_none());
        // A folder each: an AI asked about one can't look at the others.
        assert_ne!(Path::new(&pic).parent(), Path::new(&link).parent());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn only_web_links_and_nothing_hidden_in_them() {
        for bad in [
            "file:///C:/Windows/notepad.exe",
            "javascript:alert(1)",
            "https://a.example/\r\nIconFile=C:\\x",
            "not a link",
        ] {
            assert!(web(bad).is_none(), "{bad}");
        }
        assert!(web(" https://a.example/b ").is_some());
    }

    #[test]
    fn only_our_own_files_are_ever_deleted_or_read() {
        let (own, dir) = own("forget");
        let ours = own.text("hello").unwrap();
        let yours = dir.join("yours.txt");
        std::fs::write(&yours, "mine").unwrap();
        // Next to our folders, and a way back out of them.
        let beside = dir.join("kept").join("notes.txt");
        std::fs::write(&beside, "x").unwrap();
        let around = dir.join("kept").join("..").join("yours.txt");
        for p in [&yours, &beside, &around] {
            let p = p.to_string_lossy();
            own.forget(&p);
            assert_eq!(own.said(&p), None);
        }
        assert!(yours.exists() && beside.exists());
        own.forget(&ours);
        assert!(!Path::new(&ours).exists());
        assert!(!Path::new(&ours).parent().unwrap().exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn what_was_made_only_for_the_drag_is_copied() {
        let (own, dir) = own("lasting");
        let made = dir.join("mail attachment.pdf");
        std::fs::write(&made, "pdf").unwrap();
        let kept = own.lasting(made.to_string_lossy().into_owned());
        assert!(own.made(Path::new(&kept)));
        assert_eq!(std::fs::read_to_string(&kept).unwrap(), "pdf");
        // Ours already, a folder, or not in the temporary folder: left alone.
        for same in [kept, dir.to_string_lossy().into_owned(), r"E:\a.txt".into()] {
            assert_eq!(own.lasting(same.clone()), same);
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn names_windows_takes() {
        assert_eq!(tidy("a/b\\c:d?.txt", "x"), "a b c d.txt");
        assert_eq!(tidy("  ...  ", "Text"), "Text");
        assert_eq!(tidy("nul", "Text"), "Text");
        assert_eq!(tidy("COM1.txt", "File"), "File");
        assert_eq!(tidy("Company.txt", "File"), "Company.txt");
        let long = tidy(&format!("{}.pdf", "ü".repeat(200)), "x");
        assert_eq!(long.chars().count(), MAX_NAME + 4);
    }
}
