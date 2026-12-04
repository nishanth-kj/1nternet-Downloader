//! macOS `idr://` while the app is already running.
//!
//! First launch still uses argv (see `main.rs`). A second `open` / browser hand-off
//! arrives as a `kAEGetURL` Apple Event (`GURL`/`GURL`). This registers a handler
//! that feeds the same queue path as the Unix-socket IPC.

#![cfg(target_os = "macos")]

use crate::services::{decode_idr_request, spawn, QueueServiceImpl};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{class, define_class, msg_send, sel, AnyThread, ClassType, DefinedClass};
use objc2_foundation::NSString;
use std::sync::{Arc, OnceLock};

static QUEUE: OnceLock<Arc<QueueServiceImpl>> = OnceLock::new();
static HANDLER: OnceLock<Retained<RideUrlHandler>> = OnceLock::new();

const KEY_DIRECT_OBJECT: u32 = u32::from_be_bytes(*b"----");
const KINTERNET_EVENT_CLASS: u32 = u32::from_be_bytes(*b"GURL");
const KAE_GET_URL: u32 = u32::from_be_bytes(*b"GURL");

fn enqueue(raw: String) {
    let Some(qm) = QUEUE.get() else { return };
    let qm = Arc::clone(qm);
    spawn(async move {
        if let Some((url, request)) = decode_idr_request(&raw) {
            tracing::info!("Received URL from macOS open-URL event: {}", url);
            let _ = qm.add_download_with(&url, None, None, true, request).await;
        }
    });
}

define_class!(
    // SAFETY: NSObject has no extra subclassing rules; this type does not implement Drop.
    #[unsafe(super(NSObject))]
    #[name = "RideUrlHandler"]
    struct RideUrlHandler;

    impl RideUrlHandler {
        #[unsafe(method(handleGetURLEvent:withReplyEvent:))]
        fn handle_get_url(&self, event: &AnyObject, _reply: Option<&AnyObject>) {
            let desc: Option<Retained<AnyObject>> =
                unsafe { msg_send![event, paramDescriptorForKeyword: KEY_DIRECT_OBJECT] };
            let Some(desc) = desc else { return };
            let s: Option<Retained<NSString>> = unsafe { msg_send![&*desc, stringValue] };
            if let Some(s) = s {
                enqueue(s.to_string());
            }
        }
    }
);

impl RideUrlHandler {
    fn create() -> Retained<Self> {
        let this = Self::alloc().set_ivars(());
        unsafe { msg_send![super(this), init] }
    }
}

/// Registers `kAEGetURL`. Safe to call more than once; the queue is kept from the first call.
pub fn register(queue: Arc<QueueServiceImpl>) {
    let _ = QUEUE.set(queue);
    if HANDLER.get().is_some() {
        return;
    }
    let handler = RideUrlHandler::create();
    let manager: Retained<AnyObject> =
        unsafe { msg_send![class!(NSAppleEventManager), sharedAppleEventManager] };
    let selector = sel!(handleGetURLEvent:withReplyEvent:);
    unsafe {
        let _: () = msg_send![
            &*manager,
            setEventHandler: &*handler,
            andSelector: selector,
            forEventClass: KINTERNET_EVENT_CLASS,
            andEventID: KAE_GET_URL
        ];
    }
    let _ = HANDLER.set(handler);
    tracing::info!("Registered macOS kAEGetURL handler for idr:// links");
}
