//! @see https://docs.rs/objc2-app-kit/latest/objc2_app_kit/struct.NSPasteboard.html
//! @see https://nspasteboard.org

use std::{
    sync::atomic::{AtomicIsize, Ordering},
    thread,
    time::Duration,
};

use objc2::rc::Retained;
use objc2_app_kit::{NSPasteboard, NSPasteboardTypeString};
use objc2_foundation::{NSString, ns_string};

use crate::error::AppError;

/// Time after which a copied secret is removed.
const CLEAR_DELAY: Duration = Duration::from_secs(30);

/// Value of the change number when the clipboard has no secret of this app.
const NO_SECRET: isize = -1;

/// Number of the clipboard change that put a secret there.
static SECRET: AtomicIsize = AtomicIsize::new(NO_SECRET);

/// Returns the clipboard of the user, or a separate clipboard in the tests.
fn pasteboard() -> Retained<NSPasteboard> {
    if cfg!(test) {
        NSPasteboard::pasteboardWithName(ns_string!("by.plotno.skarb.test"))
    } else {
        NSPasteboard::generalPasteboard()
    }
}

/// Replaces the text of the clipboard and returns the number of the change.
fn write(text: &str, is_secret: bool) -> Result<isize, AppError> {
    let pasteboard = pasteboard();
    pasteboard.clearContents();
    let kind = unsafe { NSPasteboardTypeString };
    if !pasteboard.setString_forType(&NSString::from_str(text), kind) {
        return Err(AppError::other("the clipboard did not accept the text"));
    }
    if is_secret {
        pasteboard.setString_forType(ns_string!(""), ns_string!("org.nspasteboard.ConcealedType"));
    }
    Ok(pasteboard.changeCount())
}

/// Copies text that is not secret.
pub fn copy_text(text: &str) -> Result<(), AppError> {
    write(text, false).map(|_| ())
}

/// Copies a secret.
///
/// - marks the text as concealed for clipboard managers
/// - removes the text after a delay if the clipboard has not changed
pub fn copy_secret(text: &str) -> Result<(), AppError> {
    let change = write(text, true)?;
    SECRET.store(change, Ordering::SeqCst);
    thread::spawn(move || {
        thread::sleep(CLEAR_DELAY);
        if SECRET.load(Ordering::SeqCst) == change {
            clear_secret();
        }
    });
    Ok(())
}

/// Removes the copied secret if it is still in the clipboard.
pub fn clear_secret() {
    let change = SECRET.swap(NO_SECRET, Ordering::SeqCst);
    let pasteboard = pasteboard();
    if change != NO_SECRET && pasteboard.changeCount() == change {
        pasteboard.clearContents();
    }
}

/// Returns the text of the clipboard.
#[cfg(test)]
pub fn read_text() -> Option<String> {
    let kind = unsafe { NSPasteboardTypeString };
    pasteboard()
        .stringForType(kind)
        .map(|text| text.to_string())
}
