//! Files opened from the Finder or dropped on the Dock icon. macOS delivers
//! them to the application delegate, not on the command line.

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock, PoisonError};

use eframe::{egui::Context, UserEvent};
use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
use objc2::{ffi, sel, MainThreadMarker};
use objc2_app_kit::NSApplication;
use objc2_foundation::{NSArray, NSURL};
use winit::event_loop::EventLoop;

static OPENED: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
static WINDOW: OnceLock<Context> = OnceLock::new();

type OpenUrls = extern "C-unwind" fn(&AnyObject, Sel, &NSApplication, &NSArray<NSURL>);

/// `application:openURLs:`, which winit 0.30 does not handle.
extern "C-unwind" fn open_urls(
    _this: &AnyObject,
    _selector: Sel,
    _app: &NSApplication,
    urls: &NSArray<NSURL>,
) {
    let paths = urls.iter().filter_map(|url| url.to_file_path());
    OPENED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .extend(paths);
    if let Some(window) = WINDOW.get() {
        window.request_repaint();
    }
}

/// Add `open_urls` to winit's own application delegate. Replacing the delegate
/// is not possible, because winit 0.30 aborts when it finds another one.
fn receive_opened_files() {
    let main_thread = MainThreadMarker::new().expect("main runs on the main thread");
    let application = NSApplication::sharedApplication(main_thread);
    let delegate = application.delegate().expect("winit sets a delegate");
    let object: &AnyObject = (*delegate).as_ref();
    let class = (object.class() as *const AnyClass).cast_mut();
    // SAFETY: the type encoding "v@:@@" matches the signature of `open_urls`.
    let added = unsafe {
        ffi::class_addMethod(
            class,
            sel!(application:openURLs:),
            std::mem::transmute::<OpenUrls, Imp>(open_urls),
            c"v@:@@".as_ptr(),
        )
    };
    debug_assert!(added.as_bool());
    // AppKit looks up the delegate's methods when the delegate is set.
    application.setDelegate(None);
    application.setDelegate(Some(&delegate));
}

pub fn run(options: eframe::NativeOptions, create: eframe::AppCreator<'_>) -> eframe::Result {
    let events = EventLoop::<UserEvent>::with_user_event().build()?;
    receive_opened_files();
    let mut app = eframe::create_native(crate::app::APP_NAME, options, create, &events);
    events.run_app(&mut app)?;
    Ok(())
}

/// The files opened since the last call. New ones wake `window`.
pub fn take_opened(window: &Context) -> Vec<PathBuf> {
    WINDOW.get_or_init(|| window.clone());
    std::mem::take(&mut *OPENED.lock().unwrap_or_else(PoisonError::into_inner))
}
