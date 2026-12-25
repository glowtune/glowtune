//! The notch's Files tab: things kept at hand until you need them.
//!
//! ```text
//!  a file ───────────────► shelf_add ──────────────► shelf.json (paths only)
//!  a picture, link, text ─► shelf_keep_… ─► kept.rs ─► a file of ours ──┘
//!  Files tab ─► drag out · Open · Copy · Show in folder · Ask AI · take off
//! ```
//! Of your files only where they are gets remembered: nothing is copied, moved
//! or opened until you ask, and taking one off the list never touches it. What
//! wasn't a file yet is saved in our own folder and deleted once it's off the
//! list. What leaves by drag or Copy is always a copy. The page can only name
//! what's on the list. Paths and contents are never logged.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::kept::{Own, Said};

/// More than this would only be a second Explorer.
pub const MAX: usize = 24;

pub struct Shelf {
    path: PathBuf,
    own: Own,
    files: Mutex<Vec<String>>,
}

/// One kept file, as the tab shows it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Kept {
    name: String,
    path: String,
    size: u64,
    folder: bool,
    /// Moved, deleted, or on a drive that isn't plugged in.
    gone: bool,
    /// A link you dropped: its address.
    link: Option<String>,
    /// Text you dropped: how it starts.
    text: Option<String>,
}

/// Adds what isn't there yet, newest first. Returns how many were new.
fn add(files: &mut Vec<String>, new: Vec<String>) -> usize {
    let mut added = 0;
    for path in new {
        // Windows' file names don't care about case.
        let known = files.iter().any(|f| f.eq_ignore_ascii_case(&path));
        if !known && Path::new(&path).is_absolute() {
            files.insert(added, path);
            added += 1;
        }
    }
    files.truncate(MAX);
    added
}

fn look(path: &str, own: &Own) -> Kept {
    let p = Path::new(path);
    let meta = std::fs::metadata(p).ok();
    let folder = meta.as_ref().is_some_and(|m| m.is_dir());
    let (link, text) = match own.said(path) {
        Some(Said::Link(l)) => (Some(l), None),
        Some(Said::Text(t)) => (None, Some(t)),
        None => (None, None),
    };
    // A link or text isn't a file to you: no ".url" after its name.
    let name = if link.is_some() || text.is_some() {
        p.file_stem()
    } else {
        p.file_name()
    };
    Kept {
        name: name.map_or_else(|| path.to_string(), |n| n.to_string_lossy().into_owned()),
        path: path.to_string(),
        size: meta
            .as_ref()
            .map_or(0, |m| if folder { 0 } else { m.len() }),
        folder,
        gone: meta.is_none(),
        link,
        text,
    }
}

impl Shelf {
    /// The list in `path`; what we keep ourselves goes in the folder `own`.
    pub fn load(path: PathBuf, own: PathBuf) -> Self {
        let mut files: Vec<String> = std::fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        files.truncate(MAX);
        Self {
            path,
            own: Own::new(own),
            files: Mutex::new(files),
        }
    }

    fn files(&self) -> Vec<String> {
        self.files.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn change<T>(&self, f: impl FnOnce(&mut Vec<String>) -> T) -> T {
        let mut files = self.files.lock().unwrap_or_else(|e| e.into_inner());
        let before = files.clone();
        let out = f(&mut files);
        let save = || -> std::io::Result<()> {
            if let Some(dir) = self.path.parent() {
                std::fs::create_dir_all(dir)?;
            }
            let tmp = self.path.with_extension("json.tmp");
            std::fs::write(
                &tmp,
                serde_json::to_vec_pretty(&*files).map_err(std::io::Error::other)?,
            )?;
            std::fs::rename(tmp, &self.path)
        };
        if let Err(e) = save() {
            tracing::warn!("files tab: could not save: {}", e.kind());
            return out;
        }
        // Off the list (for good): what we saved ourselves goes with it.
        for gone in before.iter().filter(|f| !files.contains(f)) {
            self.own.forget(gone);
        }
        out
    }

    /// The address, if this is a link you kept.
    pub fn link(&self, path: &str) -> Option<String> {
        match self.own.said(path)? {
            Said::Link(l) => Some(l),
            Said::Text(_) => None,
        }
    }

    /// A file a program made only for the drag gets a copy that stays.
    pub fn lasting(&self, path: String) -> String {
        self.own.lasting(path)
    }

    /// Links and texts leave as words, not as files (only if they all are).
    fn words(&self, paths: &[String]) -> Option<String> {
        let all: Option<Vec<String>> = paths.iter().map(|p| self.own.all(p)).collect();
        all.map(|w| w.join("\r\n"))
    }

    /// Those of `paths` that are on the list and still there.
    fn known(&self, paths: &[String]) -> Result<Vec<String>, String> {
        let files = self.files();
        let there: Vec<String> = paths
            .iter()
            .filter(|p| files.contains(p) && Path::new(p).exists())
            .cloned()
            .collect();
        if there.is_empty() {
            Err("That file isn't there any more.".into())
        } else {
            Ok(there)
        }
    }
}

/// A slow drive must not hold the app up.
async fn aside<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| e.to_string())?
}

async fn publish(app: &AppHandle) -> Vec<Kept> {
    let list = shelf_list(app.clone()).await;
    let _ = app.emit_to(crate::notch::NOTCH, "shelf", &list);
    list
}

#[tauri::command]
pub async fn shelf_list(app: AppHandle) -> Vec<Kept> {
    aside(move || {
        let shelf = app.state::<Shelf>();
        Ok(shelf.files().iter().map(|f| look(f, &shelf.own)).collect())
    })
    .await
    .unwrap_or_default()
}

/// Saves something that isn't a file yet and puts it on the list; its path.
async fn keep(
    app: AppHandle,
    save: impl FnOnce(&Own) -> Option<String> + Send + 'static,
) -> Result<String, String> {
    let there = app.clone();
    let path = aside(move || {
        let shelf = there.state::<Shelf>();
        let path = save(&shelf.own).ok_or("Couldn't keep it")?;
        shelf.change(|f| add(f, vec![path.clone()]));
        Ok(path)
    })
    .await?;
    tracing::info!("files tab: keeping 1 more (ours)");
    publish(&app).await;
    Ok(path)
}

/// A picture dragged out of a browser: its bytes are the body, its name is in
/// the "name" header (percent-encoded).
#[tauri::command]
pub async fn shelf_keep_picture(
    request: tauri::ipc::Request<'_>,
    app: AppHandle,
) -> Result<String, String> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err("Couldn't keep it".into());
    };
    if bytes.len() > crate::kept::MAX_BYTES {
        return Err("That picture is too big".into());
    }
    let bytes = bytes.clone();
    let name = request
        .headers()
        .get("name")
        .and_then(|n| n.to_str().ok())
        .and_then(|n| reqwest::Url::parse(&format!("https://x/?n={n}")).ok())
        .and_then(|u| u.query_pairs().next().map(|(_, n)| n.into_owned()))
        .unwrap_or_default();
    keep(app, move |own| own.picture(&name, &bytes)).await
}

#[tauri::command]
pub async fn shelf_keep_link(url: String, title: String, app: AppHandle) -> Result<String, String> {
    keep(app, move |own| own.link(&url, &title)).await
}

#[tauri::command]
pub async fn shelf_keep_text(text: String, app: AppHandle) -> Result<String, String> {
    keep(app, move |own| own.text(&text)).await
}

/// Keeps the files; returns how many weren't on the list yet.
#[tauri::command]
pub async fn shelf_add(paths: Vec<String>, app: AppHandle) -> usize {
    let added = app.state::<Shelf>().change(|f| add(f, paths));
    tracing::info!("files tab: keeping {added} more");
    publish(&app).await;
    added
}

/// Takes things off the list (all of them without `paths`). Your files stay
/// where they are; pictures, links and text we saved are deleted.
#[tauri::command]
pub async fn shelf_remove(paths: Option<Vec<String>>, app: AppHandle) {
    app.state::<Shelf>().change(|f| match &paths {
        Some(paths) => f.retain(|x| !paths.contains(x)),
        None => f.clear(),
    });
    publish(&app).await;
}

/// Opens a kept file with its usual app, or shows it in its folder.
#[tauri::command]
pub async fn shelf_open(path: String, folder: bool, app: AppHandle) -> Result<(), String> {
    aside(move || {
        let path = app.state::<Shelf>().known(&[path])?.remove(0);
        if folder {
            return crate::drop_ask::drop_reveal(path);
        }
        sys::open(&path)
    })
    .await
}

/// A small picture of a kept file: width and height (u32, little-endian), then
/// RGBA. Empty if Windows has none (the page draws a plain sheet).
#[tauri::command]
pub async fn shelf_picture(path: String, app: AppHandle) -> tauri::ipc::Response {
    let bytes = aside(move || {
        let path = app.state::<Shelf>().known(&[path])?.remove(0);
        // Its own thread: Windows' preview makers want one of their own kind.
        std::thread::spawn(move || sys::picture(&path))
            .join()
            .map_err(|_| "no picture".to_string())
    })
    .await
    .ok()
    .flatten()
    .unwrap_or_default();
    tauri::ipc::Response::new(bytes)
}

/// Puts the files on the clipboard, to paste as copies (links and text as words).
#[tauri::command]
pub async fn shelf_copy(paths: Vec<String>, app: AppHandle) -> Result<(), String> {
    on_main(app, paths, |_, paths, words| match words {
        Some(words) => crate::agent_tools::copy_text(words),
        None => sys::copy(&paths),
    })
    .await
}

/// Drags the files out of the notch; the mouse button is down. Returns once
/// they're dropped: whether anything took them.
#[tauri::command]
pub async fn shelf_drag(paths: Vec<String>, app: AppHandle) -> Result<bool, String> {
    on_main(app, paths, |app, paths, words| {
        let notch = app
            .get_webview_window(crate::notch::NOTCH)
            .ok_or("no notch")?;
        sys::drag(&notch, &paths, words.as_deref())
    })
    .await
}

/// Windows' clipboard and drags belong to the thread the windows live on. (The
/// files are checked before, off it.)
async fn on_main<T: Send + 'static>(
    app: AppHandle,
    paths: Vec<String>,
    f: impl FnOnce(&AppHandle, Vec<String>, Option<String>) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    aside(move || {
        let paths = app.state::<Shelf>().known(&paths)?;
        let words = app.state::<Shelf>().words(&paths);
        let (tx, rx) = std::sync::mpsc::channel();
        let there = app.clone();
        app.run_on_main_thread(move || {
            let _ = tx.send(f(&there, paths, words));
        })
        .map_err(|e| e.to_string())?;
        rx.recv().map_err(|e| e.to_string())?
    })
    .await
}

#[cfg(windows)]
mod sys {
    use tauri::WebviewWindow;
    use windows::Win32::Foundation::{
        DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, S_OK,
    };
    use windows::Win32::Foundation::{HWND, SIZE};
    use windows::Win32::Graphics::Gdi::{
        BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC,
        GetDIBits, GetObjectW, HBITMAP, ReleaseDC,
    };
    use windows::Win32::System::Com::{
        COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize, DVASPECT_CONTENT, FORMATETC,
        IDataObject, STGMEDIUM, STGMEDIUM_0, TYMED_HGLOBAL,
    };
    use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
    use windows::Win32::System::Ole::{
        CF_UNICODETEXT, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_NONE, IDropSource,
        IDropSource_Impl, OleFlushClipboard, OleInitialize, OleSetClipboard, OleUninitialize,
    };
    use windows::Win32::System::SystemServices::{MK_LBUTTON, MK_RBUTTON, MODIFIERKEYS_FLAGS};
    use windows::Win32::UI::Shell::Common::ITEMIDLIST;
    use windows::Win32::UI::Shell::{
        BHID_DataObject, ILFree, IShellItemImageFactory, SHCreateDataObject,
        SHCreateItemFromParsingName, SHCreateShellItemArrayFromIDLists, SHDoDragDrop,
        SHParseDisplayName, SIIGBF_THUMBNAILONLY, ShellExecuteW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GetWindowLongPtrW, SW_SHOWNORMAL, SetWindowLongPtrW, WS_EX_LAYERED,
        WS_EX_TRANSPARENT,
    };
    use windows::core::{BOOL, HRESULT, HSTRING, PCWSTR, Result, implement, w};

    /// The longest side of a picture, px.
    const PICTURE: i32 = 256;

    pub fn open(path: &str) -> std::result::Result<(), String> {
        // SAFETY: a shell call with strings that outlive it.
        let r = unsafe {
            ShellExecuteW(
                None,
                w!("open"),
                &HSTRING::from(path),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
        if r.0 as isize > 32 {
            Ok(())
        } else {
            Err("Windows has no app to open it with.".into())
        }
    }

    /// Shell item ids, freed with this.
    struct Ids(Vec<*mut ITEMIDLIST>);

    impl Drop for Ids {
        fn drop(&mut self) {
            for id in &self.0 {
                // SAFETY: ours, made by SHParseDisplayName, freed once.
                unsafe { ILFree(Some(*id)) };
            }
        }
    }

    /// The files as Explorer hands them over.
    fn data(paths: &[String]) -> Result<IDataObject> {
        let mut ids = Ids(Vec::new());
        // SAFETY: shell calls with live strings and ids that outlive them.
        unsafe {
            for p in paths {
                let mut id = std::ptr::null_mut();
                SHParseDisplayName(&HSTRING::from(p.as_str()), None, &mut id, 0, None)?;
                ids.0.push(id);
            }
            let list: Vec<*const ITEMIDLIST> = ids.0.iter().map(|p| p.cast_const()).collect();
            SHCreateShellItemArrayFromIDLists(&list)?.BindToHandler(None, &BHID_DataObject)
        }
    }

    /// Words as any text field takes them.
    fn words_data(words: &str) -> Result<IDataObject> {
        let wide: Vec<u16> = words.encode_utf16().chain(Some(0)).collect();
        // SAFETY: the block is sized for `wide`; once SetData took it (`true`)
        // the data object frees it.
        unsafe {
            let data: IDataObject = SHCreateDataObject(None, None, None)?;
            let mem = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2)?;
            let p = GlobalLock(mem).cast::<u16>();
            if p.is_null() {
                return Err(windows::core::Error::from_thread());
            }
            std::ptr::copy_nonoverlapping(wide.as_ptr(), p, wide.len());
            let _ = GlobalUnlock(mem);
            let medium = STGMEDIUM {
                tymed: TYMED_HGLOBAL.0 as u32,
                u: STGMEDIUM_0 { hGlobal: mem },
                pUnkForRelease: std::mem::ManuallyDrop::new(None),
            };
            data.SetData(&text_format(), &medium, true)?;
            Ok(data)
        }
    }

    fn text_format() -> FORMATETC {
        FORMATETC {
            cfFormat: CF_UNICODETEXT.0,
            ptd: std::ptr::null_mut(),
            dwAspect: DVASPECT_CONTENT.0,
            lindex: -1,
            tymed: TYMED_HGLOBAL.0 as u32,
        }
    }

    /// OLE on this thread, for as long as this lives.
    struct Ole;

    impl Ole {
        fn new() -> Result<Self> {
            // SAFETY: paired with OleUninitialize in Drop.
            unsafe { OleInitialize(None)? };
            Ok(Self)
        }
    }

    impl Drop for Ole {
        fn drop(&mut self) {
            // SAFETY: undoes this thread's OleInitialize.
            unsafe { OleUninitialize() };
        }
    }

    pub fn copy(paths: &[String]) -> std::result::Result<(), String> {
        let go = || -> Result<()> {
            let _ole = Ole::new()?;
            let data = data(paths)?;
            // SAFETY: a live data object; flushed, it outlives us.
            unsafe {
                OleSetClipboard(&data)?;
                OleFlushClipboard()
            }
        };
        go().map_err(|e| e.message())
    }

    /// The window lets the mouse through while this lives: a drag starts on the
    /// notch, and its (mostly empty) window would swallow the drop otherwise.
    struct Ghost(HWND, isize);

    impl Ghost {
        fn new(hwnd: HWND) -> Self {
            // SAFETY: style bits of our own window, put back in Drop.
            unsafe {
                let was = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                let through = (WS_EX_TRANSPARENT | WS_EX_LAYERED).0 as isize;
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, was | through);
                Self(hwnd, was)
            }
        }
    }

    impl Drop for Ghost {
        fn drop(&mut self) {
            // SAFETY: as above.
            unsafe { SetWindowLongPtrW(self.0, GWL_EXSTYLE, self.1) };
        }
    }

    /// Windows' usual drag, except that letting go on the notch itself drops
    /// nothing: with the window clicked through (`Ghost`), the file would land
    /// in whatever is behind it.
    #[implement(IDropSource)]
    struct Source(WebviewWindow);

    impl IDropSource_Impl for Source_Impl {
        fn QueryContinueDrag(&self, escape: BOOL, keys: MODIFIERKEYS_FLAGS) -> HRESULT {
            let held = keys.0 & (MK_LBUTTON.0 | MK_RBUTTON.0) != 0;
            match after(escape.as_bool(), held, || {
                crate::notch::under_pointer(&self.0)
            }) {
                Next::Go => S_OK,
                Next::Drop => DRAGDROP_S_DROP,
                Next::Cancel => DRAGDROP_S_CANCEL,
            }
        }

        fn GiveFeedback(&self, _effect: DROPEFFECT) -> HRESULT {
            DRAGDROP_S_USEDEFAULTCURSORS
        }
    }

    #[derive(Debug, PartialEq)]
    enum Next {
        Go,
        Drop,
        Cancel,
    }

    fn after(escape: bool, held: bool, on_notch: impl FnOnce() -> bool) -> Next {
        if escape {
            Next::Cancel
        } else if held {
            Next::Go
        } else if on_notch() {
            Next::Cancel
        } else {
            Next::Drop
        }
    }

    #[cfg(test)]
    #[test]
    fn a_file_let_go_on_the_notch_goes_nowhere() {
        assert_eq!(after(false, true, || true), Next::Go);
        assert_eq!(after(false, false, || true), Next::Cancel);
        assert_eq!(after(false, false, || false), Next::Drop);
        assert_eq!(after(true, true, || false), Next::Cancel);
    }

    /// Drags the files out, or only `words` if there are some.
    pub fn drag(
        from: &WebviewWindow,
        paths: &[String],
        words: Option<&str>,
    ) -> std::result::Result<bool, String> {
        let hwnd = from.hwnd().map_err(|e| e.to_string())?;
        // Let go already: Windows would drop right here.
        if !crate::notch::win::any_button_down() {
            return Ok(false);
        }
        let go = || -> Result<bool> {
            let _ole = Ole::new()?;
            let data = words.map_or_else(|| data(paths), words_data)?;
            let _ghost = Ghost::new(hwnd);
            let source: IDropSource = Source(from.clone()).into();
            // SAFETY: a live data object, source and window; Windows supplies
            // the picture. Only copies: the kept file is never moved.
            let took = unsafe { SHDoDragDrop(Some(hwnd), &data, &source, DROPEFFECT_COPY)? };
            Ok(took != DROPEFFECT_NONE)
        };
        tracing::info!("files tab: dragging {} out", paths.len());
        let took = go().map_err(|e| e.message());
        tracing::info!("files tab: the drag ended (taken: {})", took == Ok(true));
        took
    }

    struct Bitmap(HBITMAP);

    impl Drop for Bitmap {
        fn drop(&mut self) {
            // SAFETY: our own bitmap, deleted once.
            unsafe {
                let _ = DeleteObject(self.0.into());
            }
        }
    }

    /// Windows' own preview of the file, if it has one. On a thread of its own.
    pub fn picture(path: &str) -> Option<Vec<u8>> {
        // SAFETY: COM on this thread, undone at the end.
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().ok()?;
            let out = preview(path).ok();
            CoUninitialize();
            out
        }
    }

    fn preview(path: &str) -> Result<Vec<u8>> {
        // SAFETY: shell and GDI calls; every size is checked against the
        // bitmap's own before it's read.
        unsafe {
            let item: IShellItemImageFactory =
                SHCreateItemFromParsingName(&HSTRING::from(path), None)?;
            let bmp = Bitmap(item.GetImage(
                SIZE {
                    cx: PICTURE,
                    cy: PICTURE,
                },
                SIIGBF_THUMBNAILONLY,
            )?);
            let mut info = BITMAP::default();
            GetObjectW(
                bmp.0.into(),
                std::mem::size_of::<BITMAP>() as i32,
                Some((&raw mut info).cast()),
            );
            let (w, h) = (info.bmWidth, info.bmHeight.abs());
            if w <= 0 || h <= 0 || w > 2 * PICTURE || h > 2 * PICTURE {
                return Err(windows::core::Error::empty());
            }
            let mut out = Vec::with_capacity(8 + (w * h * 4) as usize);
            out.extend((w as u32).to_le_bytes());
            out.extend((h as u32).to_le_bytes());
            out.resize(8 + (w * h * 4) as usize, 0);
            let mut want = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h, // top row first
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let dc = GetDC(None);
            let rows = GetDIBits(
                dc,
                bmp.0,
                0,
                h as u32,
                Some(out[8..].as_mut_ptr().cast()),
                &mut want,
                DIB_RGB_COLORS,
            );
            ReleaseDC(None, dc);
            if rows != h {
                return Err(windows::core::Error::empty());
            }
            // BGRA, premultiplied, to RGBA. Pictures without see-through parts
            // often leave the fourth byte empty.
            let solid = info.bmBitsPixel < 32 || out[8..].chunks_exact(4).all(|p| p[3] == 0);
            for p in out[8..].chunks_exact_mut(4) {
                p.swap(0, 2);
                if solid {
                    p[3] = 255;
                } else if p[3] > 0 {
                    let a = u32::from(p[3]);
                    for c in &mut p[..3] {
                        *c = (u32::from(*c) * 255 / a).min(255) as u8;
                    }
                }
            }
            Ok(out)
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use windows::Win32::System::Ole::{CF_HDROP, ReleaseStgMedium};

        #[test]
        fn a_link_leaves_as_words_not_as_a_file() {
            let _ole = Ole::new().unwrap();
            let said = "https://lamps.example/ü";
            let data = words_data(said).expect("a data object");
            // SAFETY: a live data object; the block it hands out is read while
            // locked, up to its own size, and released after.
            let got = unsafe {
                let mut m = data.GetData(&text_format()).expect("text");
                let mem = m.u.hGlobal;
                let len = windows::Win32::System::Memory::GlobalSize(mem) / 2;
                let p = GlobalLock(mem).cast::<u16>();
                let wide = std::slice::from_raw_parts(p, len).to_vec();
                let _ = GlobalUnlock(mem);
                ReleaseStgMedium(&mut m);
                wide
            };
            let end = got.iter().position(|&c| c == 0).unwrap();
            assert_eq!(String::from_utf16_lossy(&got[..end]), said);
            let files = FORMATETC {
                cfFormat: CF_HDROP.0,
                ..text_format()
            };
            // SAFETY: asks a live data object about one format.
            assert_ne!(unsafe { data.QueryGetData(&files) }, S_OK);
        }

        #[test]
        fn files_leave_as_a_list_every_app_understands() {
            let dir = std::env::temp_dir().join(format!("glowtune-shelf-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            let paths: Vec<String> = ["a b.txt", "ü.txt"]
                .iter()
                .map(|n| {
                    let p = dir.join(n);
                    std::fs::write(&p, "x").unwrap();
                    p.to_string_lossy().into_owned()
                })
                .collect();
            let _ole = Ole::new().unwrap();
            let data = data(&paths).expect("a data object");
            let want = FORMATETC {
                cfFormat: CF_HDROP.0,
                ptd: std::ptr::null_mut(),
                dwAspect: DVASPECT_CONTENT.0,
                lindex: -1,
                tymed: TYMED_HGLOBAL.0 as u32,
            };
            // SAFETY: asks a live data object about one format.
            assert_eq!(unsafe { data.QueryGetData(&want) }, S_OK);
            assert!(super::data(&[dir.join("no.txt").to_string_lossy().into_owned()]).is_err());
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

#[cfg(not(windows))]
mod sys {
    const NO: &str = "Not on this system";

    pub fn open(_: &str) -> Result<(), String> {
        Err(NO.into())
    }
    pub fn copy(_: &[String]) -> Result<(), String> {
        Err(NO.into())
    }
    pub fn drag(_: &tauri::WebviewWindow, _: &[String], _: Option<&str>) -> Result<bool, String> {
        Err(NO.into())
    }
    pub fn picture(_: &str) -> Option<Vec<u8>> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(name: &str) -> String {
        std::env::temp_dir()
            .join(name)
            .to_string_lossy()
            .into_owned()
    }

    #[test]
    fn newest_first_once_each_and_not_too_many() {
        let mut files = vec![at("a.txt")];
        let n = add(
            &mut files,
            vec![
                at("b.txt"),
                at("A.TXT"),
                at("c.txt"),
                "no-folder.txt".into(),
            ],
        );
        // "A.TXT" is the same file, a bare name could be any file.
        assert_eq!(n, 2);
        assert_eq!(files, [at("b.txt"), at("c.txt"), at("a.txt")]);
        add(&mut files, (0..40).map(|i| at(&format!("{i}"))).collect());
        assert_eq!(files.len(), MAX);
        assert_eq!(files[0], at("0"));
    }

    #[test]
    fn it_remembers_only_paths_and_never_touches_the_files() {
        let dir = std::env::temp_dir().join(format!("glowtune-keep-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("notes.txt");
        std::fs::write(&file, "hello").unwrap();
        let path = file.to_string_lossy().into_owned();
        let load = || Shelf::load(dir.join("shelf.json"), dir.join("kept"));
        let shelf = load();
        shelf.change(|f| add(f, vec![path.clone()]));

        let again = load();
        assert_eq!(again.files(), std::slice::from_ref(&path));
        let kept = look(&path, &again.own);
        assert_eq!((kept.link, kept.text), (None, None), "yours isn't opened");
        assert_eq!(
            (kept.name.as_str(), kept.size, kept.gone),
            ("notes.txt", 5, false)
        );
        // Only files on the list can be opened, copied or dragged.
        assert!(again.known(std::slice::from_ref(&path)).is_ok());
        assert!(
            again
                .known(&[dir.join("shelf.json").to_string_lossy().into_owned()])
                .is_err()
        );

        again.change(|f| f.clear());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "hello");
        std::fs::remove_file(&file).unwrap();
        assert!(look(&path, &again.own).gone);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn what_we_saved_goes_when_its_taken_off_the_list() {
        let dir = std::env::temp_dir().join(format!("glowtune-ours-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let shelf = Shelf::load(dir.join("shelf.json"), dir.join("kept"));
        let link = shelf
            .own
            .link("https://lamps.example/", "Lamps")
            .expect("a link");
        let text = shelf.own.text("Above your eyes").expect("text");
        shelf.change(|f| add(f, vec![link.clone(), text.clone()]));
        let card = look(&link, &shelf.own);
        assert_eq!(card.name, "Lamps");
        assert_eq!(card.link.as_deref(), Some("https://lamps.example/"));
        assert_eq!(
            shelf.words(&[link.clone(), text.clone()]).as_deref(),
            Some("https://lamps.example/\r\nAbove your eyes")
        );
        let yours = dir.join("shelf.json").to_string_lossy().into_owned();
        assert_eq!(shelf.words(&[link.clone(), yours]), None);

        shelf.change(|f| f.retain(|p| *p != link));
        assert!(!Path::new(&link).exists() && Path::new(&text).exists());
        // Pushed off the end by newer ones, too.
        shelf.change(|f| add(f, (0..MAX).map(|i| at(&format!("n{i}"))).collect()));
        assert!(!Path::new(&text).exists());
        let _ = std::fs::remove_dir_all(dir);
    }
}
