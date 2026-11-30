//! The URL allowlist for everything HorizonUI hands to the platform's URL handler (`App::open_url`).
//!
//! Only `http://`, `https://` and `mailto:` URLs open. Everything else is refused: relative paths and `#` anchors
//! (a desktop app has no base URL to resolve them against, and the platform may treat them as local files or
//! programs), `file:`, `smb:`, `javascript:`, `data:` and custom app schemes, and any URL with whitespace or control
//! characters (a leading space or NBSP, a scheme split by a tab). The scheme must be spelled literally, so a
//! percent-encoded one (`%68ttps:`) does not pass.
//!
//! Components that open URLs (`Link`, `BreadcrumbItem`, chat markdown and source chips) go through [`open_url`].
//! The opt-out is per component (`Link::href_unchecked`, `BreadcrumbItem::href_unchecked`) and opens any URL: never
//! use it with untrusted data.

use gpui::App;

/// Whether [`open_url`] opens `url`: `http://` or `https://` with a host, or `mailto:` with an address (schemes
/// case-insensitive), and no whitespace or control characters anywhere.
pub fn is_openable_url(url: &str) -> bool {
    if url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    let scheme_len = url.find(':').unwrap_or(0);
    let (scheme, rest) = (&url[..scheme_len], url.get(scheme_len + 1..).unwrap_or(""));
    if scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https") {
        // A host after `//`, not a path (`https:///x`) or a UNC-style `https://\host`.
        rest.strip_prefix("//").and_then(|host| host.chars().next()).is_some_and(|c| !matches!(c, '/' | '\\'))
    } else {
        scheme.eq_ignore_ascii_case("mailto") && !rest.is_empty()
    }
}

/// Opens `url` with the platform's handler when [`is_openable_url`] allows it; returns whether it did.
pub fn open_url(url: &str, cx: &mut App) -> bool {
    let open = is_openable_url(url);
    if open {
        cx.open_url(url);
    }
    open
}

#[cfg(test)]
mod tests {
    use super::is_openable_url;

    #[test]
    fn opens_http_https_and_mailto() {
        for url in [
            "http://example.com",
            "https://example.com/a?b=c#d",
            "HTTPS://EXAMPLE.COM",
            "https://user@example.com:8443/x",
            "mailto:a@b.c",
            "MailTo:a@b.c?subject=hi",
        ] {
            assert!(is_openable_url(url), "{url:?} should open");
        }
    }

    #[test]
    fn refuses_everything_else() {
        for url in [
            "",
            "docs/rate-table",
            "#anchor",
            "?q=1",
            "/Applications/Calculator.app",
            "~/x",
            "./run.command",
            "cmd.exe",
            "C:\\Windows\\System32\\calc.exe",
            "//evil.example",
            "\\\\evil.example\\share",
            "file:///etc/passwd",
            "FILE:///Applications/Calculator.app",
            "smb://evil.example/share",
            "javascript:alert(1)",
            "JavaScript:alert(1)",
            "data:text/html,<script>alert(1)</script>",
            "vbscript:msgbox",
            "x-custom-app://open?cmd=1",
            " https://example.com",
            "\u{a0}https://example.com",
            "https://example.com ",
            "\thttps://example.com",
            "ht\ttps://example.com",
            "https://exa\nmple.com",
            "\u{200b}https://example.com",
            "%68ttps://example.com",
            "%6Aavascript:alert(1)",
            "https%3A//example.com",
            "http:example.com",
            "http:/example.com",
            "https://",
            "https:///etc/passwd",
            "https://\\evil.example",
            "mailto:",
        ] {
            assert!(!is_openable_url(url), "{url:?} should not open");
        }
    }
}
