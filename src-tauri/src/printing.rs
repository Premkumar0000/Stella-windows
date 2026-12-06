//! Printing and PDF export of the app window.
//!
//! Tauri's built-in `print()` on macOS asks WebKit for a print operation but never sizes the
//! operation's view, and WebKit then lays out nothing — the print preview is blank. Here we size
//! the view to the web view's bounds (the documented WebKit requirement) and choose paper/margins.
//! The same operation can write straight to a PDF file without showing the panel.

use std::path::PathBuf;

/// Paper sizes in points (1 pt = 1/72 inch), always given portrait; see `landscape`.
fn paper(paper: &str) -> ((f64, f64), f64) {
    match paper {
        "A5" => ((419.53, 595.28), 24.0),
        "A4L" => ((595.28, 841.89), 24.0),
        "thermal80" => ((226.77, 1700.0), 6.0),
        "thermal58" => ((164.41, 1700.0), 4.0),
        _ => ((595.28, 841.89), 30.0),
    }
}

#[cfg(target_os = "macos")]
pub fn run(window: &tauri::WebviewWindow, paper_name: &str, pdf: Option<PathBuf>) -> Result<(), String> {
    let ((w, h), margin) = paper(paper_name);
    let landscape = paper_name == "A4L";
    let (tx, rx) = std::sync::mpsc::channel::<Result<(), String>>();
    window
        .with_webview(move |pv| {
            use objc2::AllocAnyThread;
            use objc2_app_kit::{NSPaperOrientation, NSPrintInfo, NSPrintJobSavingURL, NSPrintSaveJob, NSPrintingPaginationMode};
            use objc2_foundation::{NSObjectProtocol, NSSize, NSString, NSURL};
            use objc2_web_kit::WKWebView;
            // SAFETY: on macOS `inner()` is the live WKWebView; this closure runs on the main thread.
            let result = unsafe {
                let wk: &WKWebView = &*pv.inner().cast::<WKWebView>();
                // WKWebView printing exists from macOS 11; refuse cleanly on anything older.
                if !wk.respondsToSelector(objc2::sel!(printOperationWithPrintInfo:)) {
                    let _ = tx.send(Err("Printing needs macOS 11 or later".to_string()));
                    return;
                }
                let shared = NSPrintInfo::sharedPrintInfo();
                let info = NSPrintInfo::initWithDictionary(NSPrintInfo::alloc(), &shared.dictionary());
                info.setPaperSize(NSSize::new(w, h));
                if landscape {
                    info.setOrientation(NSPaperOrientation::Landscape);
                } else {
                    info.setOrientation(NSPaperOrientation::Portrait);
                }
                info.setTopMargin(margin);
                info.setBottomMargin(margin);
                info.setLeftMargin(margin);
                info.setRightMargin(margin);
                info.setHorizontalPagination(NSPrintingPaginationMode::Fit);
                info.setVerticalPagination(NSPrintingPaginationMode::Automatic);
                info.setHorizontallyCentered(false);
                info.setVerticallyCentered(false);
                if let Some(path) = &pdf {
                    info.setJobDisposition(NSPrintSaveJob);
                    let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
                    info.dictionary().insert(NSPrintJobSavingURL, &*url);
                }
                let op = wk.printOperationWithPrintInfo(&info);
                // The essential fix: give the print view a real size so WebKit lays the page out.
                if let Some(view) = op.view() {
                    view.setFrame(wk.bounds());
                }
                op.setShowsPrintPanel(pdf.is_none());
                op.setShowsProgressPanel(pdf.is_none());
                op.setCanSpawnSeparateThread(true);
                match wk.window() {
                    Some(win) => {
                        op.runOperationModalForWindow_delegate_didRunSelector_contextInfo(&win, None, None, std::ptr::null_mut());
                        Ok(())
                    }
                    None => Err("The window is not ready".to_string()),
                }
            };
            let _ = tx.send(result);
        })
        .map_err(|e| e.to_string())?;
    rx.recv_timeout(std::time::Duration::from_secs(10)).map_err(|_| "Printing did not start".to_string())?
}

/// Other platforms: WebView2 (Windows) prints the page correctly through Tauri's own print().
#[cfg(not(target_os = "macos"))]
pub fn run(window: &tauri::WebviewWindow, _paper_name: &str, pdf: Option<PathBuf>) -> Result<(), String> {
    if pdf.is_some() {
        return Err("Use Print and choose \"Microsoft Print to PDF\" to save a PDF on this computer".into());
    }
    window.print().map_err(|e| e.to_string())
}

/// Waits until a PDF written by the print system exists and has stopped growing.
pub fn wait_for_file(path: &std::path::Path, timeout: std::time::Duration) -> bool {
    let start = std::time::Instant::now();
    let mut last = 0u64;
    let mut stable = 0;
    while start.elapsed() < timeout {
        if let Ok(m) = std::fs::metadata(path) {
            if m.len() > 0 && m.len() == last {
                stable += 1;
                if stable >= 3 {
                    return true;
                }
            } else {
                stable = 0;
                last = m.len();
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    false
}

/// Development only: saves a PNG snapshot of the web view (used for README screenshots).
/// Captures only Stella's own web content, so it needs no screen-recording permission.
#[cfg(all(debug_assertions, target_os = "macos"))]
pub fn snapshot_png(window: &tauri::WebviewWindow, out: PathBuf) -> Result<(), String> {
    let (tx, rx) = std::sync::mpsc::channel::<Result<(), String>>();
    window
        .with_webview(move |pv| {
            use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSImage};
            use objc2_foundation::{NSDictionary, NSError};
            use objc2_web_kit::WKWebView;
            // SAFETY: on macOS `inner()` is the live WKWebView; this closure runs on the main thread.
            unsafe {
                let wk: &WKWebView = &*pv.inner().cast::<WKWebView>();
                let tx2 = tx.clone();
                let out2 = out.clone();
                let block = block2::RcBlock::new(move |img: *mut NSImage, _err: *mut NSError| {
                    let res = (|| {
                        let img = img.as_ref().ok_or("no image")?;
                        let tiff = img.TIFFRepresentation().ok_or("no tiff")?;
                        let rep = NSBitmapImageRep::imageRepWithData(&tiff).ok_or("no bitmap")?;
                        let props = NSDictionary::new();
                        let png = rep
                            .representationUsingType_properties(NSBitmapImageFileType::PNG, &props)
                            .ok_or("no png")?;
                        std::fs::write(&out2, png.to_vec()).map_err(|_| "write failed")?;
                        Ok::<(), &str>(())
                    })();
                    let _ = tx2.send(res.map_err(|e| e.to_string()));
                });
                wk.takeSnapshotWithConfiguration_completionHandler(None, &block);
            }
        })
        .map_err(|e| e.to_string())?;
    rx.recv_timeout(std::time::Duration::from_secs(15)).map_err(|_| "snapshot timed out".to_string())?
}
