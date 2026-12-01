//! Files opened from Finder or the Dock: double-click, "Open With", or a
//! drop on the Dock icon. macOS sends them as an "open documents" Apple
//! event, not as program arguments, and winit doesn't handle that event.
//! A handler is installed when the app is about to finish launching (AppKit
//! installs its own default before that, and the event for the files that
//! launched the app arrives right after); it queues the paths for the app.
//!
//! Quitting from the Dock, logging out or shutting down send a "quit
//! application" Apple event, which AppKit turns into terminating the app
//! there and then (winit doesn't ask the app first). A handler for it
//! hands it to the app instead, which asks about unsaved edits first.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use eframe::egui;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{class, define_class, msg_send, sel, ClassType};
use objc2_foundation::{NSAppleEventDescriptor, NSNotification, NSNotificationCenter, NSString};

static OPENED: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
/// The system asked the app to quit (Dock, logout, shutdown).
static QUIT: AtomicBool = AtomicBool::new(false);
static CTX: OnceLock<egui::Context> = OnceLock::new();

const fn four_cc(c: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*c)
}
const CORE_EVENT_CLASS: u32 = four_cc(b"aevt");
const OPEN_DOCUMENTS: u32 = four_cc(b"odoc");
const DIRECT_OBJECT: u32 = four_cc(b"----");
const QUIT_APPLICATION: u32 = four_cc(b"quit");

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "MapacheOpenDocuments"]
    struct Handler;

    impl Handler {
        #[unsafe(method(willFinishLaunching:))]
        fn will_finish_launching(&self, _note: &NSNotification) {
            unsafe {
                let manager: Retained<AnyObject> = msg_send![class!(NSAppleEventManager), sharedAppleEventManager];
                let _: () = msg_send![
                    &*manager,
                    setEventHandler: self,
                    andSelector: sel!(openDocuments:withReply:),
                    forEventClass: CORE_EVENT_CLASS,
                    andEventID: OPEN_DOCUMENTS
                ];
                let _: () = msg_send![
                    &*manager,
                    setEventHandler: self,
                    andSelector: sel!(quitApplication:withReply:),
                    forEventClass: CORE_EVENT_CLASS,
                    andEventID: QUIT_APPLICATION
                ];
            }
        }

        #[unsafe(method(quitApplication:withReply:))]
        fn quit_application(&self, _event: &NSAppleEventDescriptor, _reply: &NSAppleEventDescriptor) {
            QUIT.store(true, Ordering::Relaxed);
            if let Some(ctx) = CTX.get() {
                ctx.request_repaint();
            }
        }

        #[unsafe(method(openDocuments:withReply:))]
        fn open_documents(&self, event: &NSAppleEventDescriptor, _reply: &NSAppleEventDescriptor) {
            let list: Option<Retained<NSAppleEventDescriptor>> = unsafe { msg_send![event, paramDescriptorForKeyword: DIRECT_OBJECT] };
            let Some(list) = list else { return };
            let mut paths = Vec::new();
            // A list of file URLs (1-based), or a single one.
            let n = list.numberOfItems();
            let items: Vec<Retained<NSAppleEventDescriptor>> = if n > 0 { (1..=n).filter_map(|i| list.descriptorAtIndex(i)).collect() } else { vec![list] };
            for item in items {
                if let Some(path) = item.fileURLValue().and_then(|u| u.path()) {
                    paths.push(PathBuf::from(path.to_string()));
                }
            }
            if let Ok(mut q) = OPENED.lock() {
                q.extend(paths);
            }
            if let Some(ctx) = CTX.get() {
                ctx.request_repaint();
            }
        }
    }
);

/// "Mapache", capitalized, as the menu bar names the app when it runs
/// outside the app bundle (cargo run, the bare executable): there the name
/// is the process's, otherwise the executable's ("mapache").
pub fn name_the_app() {
    unsafe {
        let info: Retained<AnyObject> = msg_send![class!(NSProcessInfo), processInfo];
        let name = NSString::from_str("Mapache");
        let _: () = msg_send![&*info, setProcessName: &*name];
    }
}

/// Listen for files from Finder; call before the event loop starts.
pub fn install() {
    let handler: Retained<Handler> = unsafe { msg_send![Handler::class(), new] };
    let name = NSString::from_str("NSApplicationWillFinishLaunchingNotification");
    unsafe {
        NSNotificationCenter::defaultCenter().addObserver_selector_name_object(&handler, sel!(willFinishLaunching:), Some(&name), None);
    }
    // The notification center and the event manager don't keep it alive.
    std::mem::forget(handler);
}

/// So that files arriving while the app is idle wake it up.
pub fn set_context(ctx: &egui::Context) {
    let _ = CTX.set(ctx.clone());
}

/// Whether the system asked the app to quit since the last call.
pub fn take_quit() -> bool {
    QUIT.swap(false, Ordering::Relaxed)
}

/// Files opened from Finder since the last call.
pub fn take() -> Vec<PathBuf> {
    OPENED.lock().map(|mut q| std::mem::take(&mut *q)).unwrap_or_default()
}
