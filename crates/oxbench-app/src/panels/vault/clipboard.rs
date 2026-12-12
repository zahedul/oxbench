//! Copying secrets: the clipboard is cleared after 30 seconds if it still holds what was copied,
//! so a password doesn't linger there to be pasted by accident.

use std::time::Duration;

use eframe::egui;

const CLEAR_AFTER: Duration = Duration::from_secs(30);

pub fn copy_secret(ctx: &egui::Context, value: &str, is_secret: bool) {
    ctx.copy_text(value.to_owned());
    if is_secret {
        clear_later(value.to_owned());
    }
}

#[cfg(not(test))]
fn clear_later(value: String) {
    let value = zeroize::Zeroizing::new(value);
    // Detached on purpose: it ends on its own after the delay, and a failure only means the
    // clipboard keeps the value, which the user copied themselves.
    let _ = std::thread::Builder::new()
        .name("oxbench-clipboard-clear".to_owned())
        .spawn(move || {
            std::thread::sleep(CLEAR_AFTER);
            let Ok(mut clipboard) = arboard::Clipboard::new() else {
                return;
            };
            let still_holds_it = clipboard
                .get_text()
                .is_ok_and(|current| current.as_str() == value.as_str());
            if still_holds_it {
                let _ = clipboard.clear();
            }
        });
}

/// Tests never touch the real clipboard.
#[cfg(test)]
fn clear_later(_value: String) {
    let _ = CLEAR_AFTER;
}
