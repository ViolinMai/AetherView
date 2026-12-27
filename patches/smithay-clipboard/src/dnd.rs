use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

/// Native Wayland Drag-and-Drop event received on the compositor's `wl_data_device`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DndEvent {
    Entered,
    Left,
    Dropped(Vec<PathBuf>),
}

type Listener = Arc<dyn Fn(DndEvent) + Send + Sync + 'static>;

fn listeners() -> &'static Mutex<Vec<Listener>> {
    static LISTENERS: OnceLock<Mutex<Vec<Listener>>> = OnceLock::new();
    LISTENERS.get_or_init(|| Mutex::new(Vec::new()))
}

/// Registers a global listener callback invoked whenever the Wayland compositor delivers
/// native `wl_data_device` drag-and-drop events (`text/uri-list`).
pub fn register_dnd_listener(cb: impl Fn(DndEvent) + Send + Sync + 'static) {
    if let Ok(mut guard) = listeners().lock() {
        // Keep the latest listener set lean so re-subscribing never leaks duplicate handlers.
        guard.clear();
        guard.push(Arc::new(cb));
    }
}

pub(crate) fn emit_dnd_event(event: DndEvent) {
    let active: Vec<Listener> = match listeners().lock() {
        Ok(guard) => guard.clone(),
        Err(_) => return,
    };
    for cb in active {
        cb(event.clone());
    }
}

/// Parses an RFC 2483 `text/uri-list` payload into local filesystem `PathBuf`s.
/// Handles `file:///...`, `file://localhost/...`, raw `/...` paths, `#` comments,
/// CRLF/LF line endings, and full RFC 3986 `%XX` byte decoding (spaces, UTF-8 Arabic, etc.).
pub fn parse_uri_list(raw: &[u8]) -> Vec<PathBuf> {
    let mut paths = Vec::new();

    for line in raw.split(|&b| b == b'\n') {
        let trimmed = trim_ascii_whitespace(line);
        if trimmed.is_empty() || trimmed[0] == b'#' {
            continue;
        }

        let path_bytes = if let Some(rest) = strip_prefix_ignore_ascii_case(trimmed, b"file://localhost/") {
            let mut v = Vec::with_capacity(rest.len() + 1);
            v.push(b'/');
            v.extend_from_slice(rest);
            v
        } else if let Some(rest) = strip_prefix_ignore_ascii_case(trimmed, b"file:///") {
            let mut v = Vec::with_capacity(rest.len() + 1);
            v.push(b'/');
            v.extend_from_slice(rest);
            v
        } else if let Some(rest) = strip_prefix_ignore_ascii_case(trimmed, b"file://") {
            // Skip host component if present; keep only paths beginning at '/'.
            if let Some(slash_idx) = rest.iter().position(|&b| b == b'/') {
                rest[slash_idx..].to_vec()
            } else {
                continue;
            }
        } else if trimmed[0] == b'/' {
            trimmed.to_vec()
        } else {
            continue;
        };

        let decoded = percent_decode(&path_bytes);
        if decoded.is_empty() {
            continue;
        }

        #[cfg(unix)]
        {
            use std::ffi::OsString;
            use std::os::unix::ffi::OsStringExt;
            paths.push(PathBuf::from(OsString::from_vec(decoded)));
        }

        #[cfg(not(unix))]
        {
            if let Ok(s) = String::from_utf8(decoded) {
                paths.push(PathBuf::from(s));
            }
        }
    }

    paths
}

fn trim_ascii_whitespace(mut slice: &[u8]) -> &[u8] {
    while let Some(&first) = slice.first() {
        if first.is_ascii_whitespace() {
            slice = &slice[1..];
        } else {
            break;
        }
    }
    while let Some(&last) = slice.last() {
        if last.is_ascii_whitespace() {
            slice = &slice[..slice.len() - 1];
        } else {
            break;
        }
    }
    slice
}

fn strip_prefix_ignore_ascii_case<'a>(input: &'a [u8], prefix: &[u8]) -> Option<&'a [u8]> {
    if input.len() < prefix.len() {
        return None;
    }
    let (head, tail) = input.split_at(prefix.len());
    if head.eq_ignore_ascii_case(prefix) {
        Some(tail)
    } else {
        None
    }
}

fn percent_decode(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len());
    let mut i = 0;
    while i < input.len() {
        if input[i] == b'%' && i + 2 < input.len() {
            if let (Some(hi), Some(lo)) = (hex_val(input[i + 1]), hex_val(input[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(input[i]);
        i += 1;
    }
    out
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_uri_list_with_spaces_arabic_comments_and_localhost() {
        let raw = b"# Comment line\r\n\
file:///home/user/My%20Photos/cat%20pic.png\r\n\
file://localhost/tmp/%D8%B5%D9%88%D8%B1%D8%A9.jpg\n\
\n\
file:///mnt/data/book%231.pdf\n\
http://example.com/ignored.png\n";

        let parsed = parse_uri_list(raw);
        assert_eq!(
            parsed,
            vec![
                PathBuf::from("/home/user/My Photos/cat pic.png"),
                PathBuf::from("/tmp/صورة.jpg"),
                PathBuf::from("/mnt/data/book#1.pdf"),
            ]
        );
    }

    #[test]
    fn parses_raw_absolute_paths() {
        let parsed = parse_uri_list(b"/tmp/test file.cbz\n");
        assert_eq!(parsed, vec![PathBuf::from("/tmp/test file.cbz")]);
    }
}
