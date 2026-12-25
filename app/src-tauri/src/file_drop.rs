//! Files dragged from Explorer onto the notch or desktop Glow.
//!
//! Adapted from Coucou (c) 2026 Louis Raillé, MIT License.
//!
//! Tauri's own drag-drop never hears these drags: the windows under the cursor
//! belong to the browser process. So these windows are built with Tauri's
//! handler off and the browser takes the drop itself, as Edge does. The page
//! (src/lib/fileDrop.ts) hands the dropped File objects back with
//! `chrome.webview.postMessageWithAdditionalObjects`; here they turn into real
//! paths and reach the page as a "file-drag" drop event.
//! Only paths are read (never the files), and nothing is logged but counts. A
//! file some program made only for the drag (a mail's attachment) is copied to
//! our own folder first (kept.rs): the original is gone soon.

use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

/// Starts listening for dropped files on `w` (call once, after it is built).
pub fn install(app: &AppHandle, w: &WebviewWindow) {
    #[cfg(windows)]
    win::install(app, w);
    #[cfg(not(windows))]
    let _ = (app, w);
}

#[cfg(windows)]
mod win {
    use super::*;
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2File, ICoreWebView2WebMessageReceivedEventArgs2,
    };
    use webview2_com::{WebMessageReceivedEventHandler, take_pwstr};
    use windows_core::{Interface, PWSTR};

    pub fn install(app: &AppHandle, w: &WebviewWindow) {
        let handle = app.clone();
        let label = w.label().to_string();
        let result = w.with_webview(move |webview| {
            // SAFETY: COM calls on the webview's own (main) thread, inside with_webview.
            unsafe {
                let core = match webview.controller().CoreWebView2() {
                    Ok(core) => core,
                    Err(err) => {
                        tracing::warn!("{label}: file drop: no webview: {err}");
                        return;
                    }
                };
                let name = label.clone();
                let handler = WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    // Tauri's own messages come through here too; they carry no objects.
                    let Ok(args) = args.cast::<ICoreWebView2WebMessageReceivedEventArgs2>() else {
                        return Ok(());
                    };
                    let Ok(objects) = args.AdditionalObjects() else {
                        return Ok(());
                    };
                    let mut count = 0u32;
                    objects.Count(&mut count)?;
                    if count == 0 {
                        return Ok(());
                    }
                    let mut paths = Vec::new();
                    for i in 0..count {
                        let Ok(file) = objects.GetValueAtIndex(i)?.cast::<ICoreWebView2File>()
                        else {
                            continue;
                        };
                        let mut path = PWSTR::null();
                        // One without a path must not lose the others.
                        if file.Path(&mut path).is_ok() {
                            let path = take_pwstr(path);
                            if !path.is_empty() {
                                paths.push(path);
                            }
                        }
                    }
                    tracing::info!("{name}: dropped ({} file(s))", paths.len());
                    // Off this thread: a copy can take a moment. The page hears
                    // back even with nothing in it, so it never waits.
                    let (handle, name) = (handle.clone(), name.clone());
                    std::thread::spawn(move || {
                        let paths: Vec<String> = match handle.try_state::<crate::shelf::Shelf>() {
                            Some(shelf) => paths.into_iter().map(|p| shelf.lasting(p)).collect(),
                            None => paths,
                        };
                        let _ = handle.emit_to(
                            name.as_str(),
                            "file-drag",
                            serde_json::json!({ "type": "drop", "paths": paths }),
                        );
                    });
                    Ok(())
                }));
                let mut token = 0i64;
                if let Err(err) = core.add_WebMessageReceived(&handler, &mut token) {
                    tracing::warn!("{label}: file drop: cannot listen: {err}");
                }
            }
        });
        if let Err(err) = result {
            tracing::warn!("file drop: {err}");
        }
    }
}
