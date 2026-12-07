use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use eframe::egui;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{class, define_class, msg_send, sel, ClassType};
use objc2_foundation::{NSAppleEventDescriptor, NSNotification, NSNotificationCenter, NSString};

static OPENED: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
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

pub fn name_the_app() {
    unsafe {
        let info: Retained<AnyObject> = msg_send![class!(NSProcessInfo), processInfo];
        let name = NSString::from_str("Mapache");
        let _: () = msg_send![&*info, setProcessName: &*name];
    }
}

pub fn install() {
    let handler: Retained<Handler> = unsafe { msg_send![Handler::class(), new] };
    let name = NSString::from_str("NSApplicationWillFinishLaunchingNotification");
    unsafe {
        NSNotificationCenter::defaultCenter().addObserver_selector_name_object(&handler, sel!(willFinishLaunching:), Some(&name), None);
    }
    std::mem::forget(handler);
}

pub fn set_context(ctx: &egui::Context) {
    let _ = CTX.set(ctx.clone());
}

pub fn take_quit() -> bool {
    QUIT.swap(false, Ordering::Relaxed)
}

pub fn take() -> Vec<PathBuf> {
    OPENED.lock().map(|mut q| std::mem::take(&mut *q)).unwrap_or_default()
}
