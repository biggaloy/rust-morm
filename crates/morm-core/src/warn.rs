//! The internal warning sink. Code that warns or logs calls [`warn`], never
//! `println!`, `eprintln!` or `tracing` directly: it writes to stderr now, and
//! step 47 sends it to `tracing` when that's enabled.

use std::cell::RefCell;
use std::fmt;
use std::io::{self, Write};

thread_local! {
    static CAPTURED: RefCell<Option<Vec<String>>> = const { RefCell::new(None) };
}

/// Writes one warning to stderr, as `morm: warning: <message>` on a line of its
/// own. A failed write to stderr is ignored: a warning never stops the app.
///
/// While a [`Capture`] is active on this thread, the warning goes to it
/// instead.
///
/// Never put a password, token or parameter value in `message`.
pub fn warn(message: fmt::Arguments<'_>) {
    let captured = CAPTURED.with_borrow_mut(|captured| match captured {
        Some(lines) => {
            lines.push(message.to_string());
            true
        }
        None => false,
    });
    if !captured {
        let _ = write_warning(&mut io::stderr().lock(), message);
    }
}

/// Writes one warning line to `out`, as [`warn`] does to stderr.
pub fn write_warning(out: &mut impl Write, message: fmt::Arguments<'_>) -> io::Result<()> {
    writeln!(out, "morm: warning: {message}")
}

/// Captures the warnings [`warn`] gives on this thread until it's finished or
/// dropped, so a test can check them. Not public API.
#[doc(hidden)]
#[must_use = "warnings are captured only while the Capture lives"]
pub struct Capture {
    // The capture this one replaced, restored when it ends; `None` once it has.
    previous: Option<Option<Vec<String>>>,
}

impl Capture {
    /// Starts capturing on this thread.
    pub fn start() -> Capture {
        let previous = CAPTURED.with_borrow_mut(|c| c.replace(Vec::new()));
        Capture {
            previous: Some(previous),
        }
    }

    /// Stops capturing and returns the warnings given meanwhile, in order.
    pub fn finish(mut self) -> Vec<String> {
        self.end().unwrap_or_default()
    }

    fn end(&mut self) -> Option<Vec<String>> {
        let previous = self.previous.take()?;
        CAPTURED.with_borrow_mut(|c| std::mem::replace(c, previous))
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        self.end();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_warning_is_one_prefixed_line() {
        let mut out = Vec::new();
        write_warning(&mut out, format_args!("pool {} is {}", "main", "full")).unwrap();
        assert_eq!(out, b"morm: warning: pool main is full\n");
    }

    #[test]
    fn a_capture_takes_the_warnings_given_on_its_thread() {
        let capture = Capture::start();
        warn(format_args!("one {}", 1));
        warn(format_args!("two"));
        assert_eq!(capture.finish(), ["one 1", "two"]);
        let outer = Capture::start();
        let inner = Capture::start();
        warn(format_args!("inner"));
        assert_eq!(inner.finish(), ["inner"]);
        warn(format_args!("outer"));
        assert_eq!(outer.finish(), ["outer"]);
    }
}
