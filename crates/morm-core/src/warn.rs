//! The internal warning sink. Code that warns or logs calls [`warn`], never
//! `println!`, `eprintln!` or `tracing` directly: it writes to stderr now, and
//! step 47 sends it to `tracing` when that's enabled.

use std::fmt;
use std::io::{self, Write};

/// Writes one warning to stderr, as `morm: warning: <message>` on a line of its
/// own. A failed write to stderr is ignored: a warning never stops the app.
///
/// Never put a password, token or parameter value in `message`.
pub fn warn(message: fmt::Arguments<'_>) {
    let _ = write_warning(&mut io::stderr().lock(), message);
}

/// Writes one warning line to `out`, as [`warn`] does to stderr.
pub fn write_warning(out: &mut impl Write, message: fmt::Arguments<'_>) -> io::Result<()> {
    writeln!(out, "morm: warning: {message}")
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
}
