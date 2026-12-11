//! Opening a link in the user's browser.

use std::process::Command;

use crate::{Error, Result, launch};

/// Longest link accepted. Longer ones are not links a person clicked.
const MAX_LENGTH: usize = 2048;

/// Whether `url` is a web link that is safe to hand to the system: `http` or `https`, with a
/// host, and no spaces or control characters that could be read as another argument or command.
fn is_web_link(url: &str) -> bool {
    let Some(rest) = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
    else {
        return false;
    };
    url.len() <= MAX_LENGTH
        && !rest.starts_with('/')
        && !rest.is_empty()
        && !url.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// Opens a web link in the default browser. The browser belongs to the user, so it keeps running
/// when Kira quits.
///
/// # Errors
///
/// [`Error::NotAWebLink`] for anything but an `http` or `https` link, or an I/O error if the
/// system cannot start the browser.
pub fn open_link(url: &str) -> Result<()> {
    if !is_web_link(url) {
        return Err(Error::NotAWebLink);
    }
    #[cfg(target_os = "macos")]
    let mut command = Command::new("open");
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut command = Command::new("xdg-open");
    #[cfg(windows)]
    let mut command = {
        let mut command = Command::new("rundll32");
        command.arg("url.dll,FileProtocolHandler");
        command
    };
    command.arg(url);
    launch(command)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_web_links() {
        assert!(is_web_link("https://example.com/a?b=c#d"));
        assert!(is_web_link("http://localhost:3000"));
        for refused in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "ftp://example.com",
            "mailto:a@b.c",
            "-a Calculator",
            "https://",
            "https:///path",
            "https://example.com/a b",
            "https://example.com/\n--flag",
            "",
        ] {
            assert!(!is_web_link(refused), "{refused:?}");
        }
        let long = format!("https://example.com/{}", "a".repeat(MAX_LENGTH));
        assert!(!is_web_link(&long));
    }

    #[test]
    fn refuses_a_link_that_is_not_a_web_link_without_starting_anything() {
        assert!(matches!(open_link("file:///"), Err(Error::NotAWebLink)));
    }
}
