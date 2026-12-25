//! Files opened from the Finder or dropped on the Dock icon. macOS delivers
//! them to the application delegate, not on the command line.

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock, PoisonError};

use eframe::{egui::Context, UserEvent};
use objc2::rc::Retained;
use objc2::runtime::{NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{define_class, msg_send, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{NSApplication, NSApplicationDelegate};
use objc2_foundation::{NSArray, NSURL};
use winit::event_loop::EventLoop;

static OPENED: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
static WINDOW: OnceLock<Context> = OnceLock::new();

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "MdSuiteReaderDelegate"]
    struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl NSApplicationDelegate for Delegate {
        #[unsafe(method(application:openURLs:))]
        fn open_urls(&self, _app: &NSApplication, urls: &NSArray<NSURL>) {
            let paths = urls.iter().filter_map(|url| url.to_file_path());
            OPENED
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .extend(paths);
            if let Some(window) = WINDOW.get() {
                window.request_repaint();
            }
        }
    }
);

pub fn run(options: eframe::NativeOptions, create: eframe::AppCreator<'_>) -> eframe::Result {
    let events = EventLoop::<UserEvent>::with_user_event().build()?;
    let main_thread = MainThreadMarker::new().expect("main runs on the main thread");
    let delegate: Retained<Delegate> = unsafe { msg_send![Delegate::alloc(main_thread), init] };
    // The application holds its delegate weakly, so `delegate` lives until the end.
    NSApplication::sharedApplication(main_thread)
        .setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    let mut app = eframe::create_native(crate::app::APP_NAME, options, create, &events);
    events.run_app(&mut app)?;
    Ok(())
}

/// The files opened since the last call. New ones wake `window`.
pub fn take_opened(window: &Context) -> Vec<PathBuf> {
    WINDOW.get_or_init(|| window.clone());
    std::mem::take(&mut *OPENED.lock().unwrap_or_else(PoisonError::into_inner))
}
