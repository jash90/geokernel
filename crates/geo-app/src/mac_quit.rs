//! macOS: Quit in the application menu (Cmd+Q), in the Dock and from a quit
//! event ends the program through Close All, like closing the windows does
//! (`GuiManagerD.exitAll`), so a document with changes asks first. winit's
//! application delegate has no `applicationShouldTerminate:`; it gets one
//! that cancels the termination and hands the request to the windows.

use eframe::egui;
use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
use objc2::{class, ffi, msg_send, sel};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

/// Where a quit request goes.
struct Target {
    ctx: egui::Context,
    asked: Arc<AtomicBool>,
}

static TARGET: OnceLock<Target> = OnceLock::new();

/// `NSTerminateCancel`.
const TERMINATE_CANCEL: usize = 0;
/// `NSTerminateNow`.
const TERMINATE_NOW: usize = 1;

type ShouldTerminate = unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject) -> usize;

unsafe extern "C-unwind" fn should_terminate(
    _delegate: *mut AnyObject,
    _cmd: Sel,
    _sender: *mut AnyObject,
) -> usize {
    match TARGET.get() {
        Some(target) => {
            target.asked.store(true, Ordering::Relaxed);
            target.ctx.request_repaint_of(egui::ViewportId::ROOT);
            TERMINATE_CANCEL
        }
        None => TERMINATE_NOW,
    }
}

/// Routes the quit requests of the application to `asked` and wakes `ctx`.
/// Runs on the main thread once the event loop has set its delegate.
pub(crate) fn install(ctx: &egui::Context, asked: Arc<AtomicBool>) {
    let target = Target {
        ctx: ctx.clone(),
        asked,
    };
    if TARGET.set(target).is_err() {
        return;
    }
    // SAFETY: plain messages to the shared application on the main thread;
    // the added method has the signature of `applicationShouldTerminate:`
    // (`NSApplicationTerminateReply` is an `NSUInteger`).
    unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let Some(app) = app.as_ref() else {
            return;
        };
        let delegate: *mut AnyObject = msg_send![app, delegate];
        let Some(delegate) = delegate.as_ref() else {
            return;
        };
        let class = std::ptr::from_ref::<AnyClass>(delegate.class()).cast_mut();
        let imp = std::mem::transmute::<ShouldTerminate, Imp>(should_terminate);
        let added = ffi::class_addMethod(
            class,
            sel!(applicationShouldTerminate:),
            imp,
            c"Q@:@".as_ptr(),
        );
        if added.as_bool() {
            // AppKit may have cached what the delegate answers to.
            let _: () = msg_send![app, setDelegate: delegate];
        }
    }
}
