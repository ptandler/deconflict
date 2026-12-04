//! OSC 52 clipboard writer. Terminal support is required; tmux needs
//! `set-clipboard on` to forward app-originated clipboard writes.

use super::images::base64;
use std::io::{self, Write};

const MAX_CLIPBOARD_BYTES: usize = 32 * 1024;

fn truncated(text: &str) -> String {
    if text.len() <= MAX_CLIPBOARD_BYTES {
        return text.to_string();
    }
    let mut end = MAX_CLIPBOARD_BYTES;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}\n… [truncated]", &text[..end])
}

pub(super) fn osc52_sequence(text: &str) -> String {
    let text = truncated(text);
    format!("\x1b]52;c;{}\x1b\\", base64(text.as_bytes()))
}

pub(super) fn write_osc52(text: &str) -> Result<(), String> {
    let sequence = osc52_sequence(text);
    let mut stdout = io::stdout();
    stdout
        .write_all(sequence.as_bytes())
        .map_err(|error| format!("cannot write clipboard escape: {error}"))?;
    stdout
        .flush()
        .map_err(|error| format!("cannot flush clipboard escape: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn osc52_uses_clipboard_selection_and_st_terminator() {
        assert_eq!(osc52_sequence("hi"), "\x1b]52;c;aGk=\x1b\\");
    }

    #[test]
    fn osc52_handles_utf8_and_empty_text() {
        assert_eq!(osc52_sequence(""), "\x1b]52;c;\x1b\\");
        assert_eq!(osc52_sequence("ä"), "\x1b]52;c;w6Q=\x1b\\");
    }

    #[test]
    fn osc52_truncates_long_text_at_a_char_boundary() {
        let text = "ä".repeat(20_000);
        let sequence = osc52_sequence(&text);
        assert!(sequence.starts_with("\x1b]52;c;"));
        assert!(sequence.ends_with("\x1b\\"));
        let untruncated = format!("\x1b]52;c;{}\x1b\\", base64(text.as_bytes()));
        assert!(sequence.len() < untruncated.len());
    }
}
