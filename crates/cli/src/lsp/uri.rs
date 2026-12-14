use std::path::{Path, PathBuf};

pub(super) fn uri_to_path(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let raw_path = if let Some(after_host) = rest.strip_prefix("localhost/") {
        format!("/{after_host}")
    } else if rest.starts_with('/') {
        rest.to_owned()
    } else {
        return None;
    };
    let decoded = percent_decode(&raw_path)?;
    #[cfg(windows)]
    let normalized = strip_windows_leading_slash(&decoded);
    #[cfg(not(windows))]
    let normalized = decoded;
    Some(PathBuf::from(normalized))
}

#[cfg(windows)]
fn strip_windows_leading_slash(path: &str) -> String {
    let bytes = path.as_bytes();
    if bytes.len() >= 3 && bytes[0] == b'/' && bytes[1].is_ascii_alphabetic() && bytes[2] == b':' {
        return path[1..].to_owned();
    }
    path.to_owned()
}

pub(super) fn repo_relative_path(repo_root: &Path, file_path: &Path) -> Option<String> {
    let canonical_root =
        std::fs::canonicalize(repo_root).unwrap_or_else(|_| repo_root.to_path_buf());
    let canonical_file =
        std::fs::canonicalize(file_path).unwrap_or_else(|_| file_path.to_path_buf());
    let relative = canonical_file
        .strip_prefix(&canonical_root)
        .or_else(|_| file_path.strip_prefix(repo_root))
        .ok()?;
    let joined = relative
        .components()
        .map(|component| component.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/");
    (!joined.is_empty()).then_some(joined)
}

fn percent_decode(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            let hi = hex_nibble(*bytes.get(index + 1)?)?;
            let lo = hex_nibble(*bytes.get(index + 2)?)?;
            out.push((hi << 4) | lo);
            index += 3;
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_file_uris_with_percent_encoding() {
        let parsed = uri_to_path("file:///tmp/my%20repo/src/app.ts").unwrap();
        assert_eq!(parsed, PathBuf::from("/tmp/my repo/src/app.ts"));
        let localhost = uri_to_path("file://localhost/tmp/app.rs").unwrap();
        assert_eq!(localhost, PathBuf::from("/tmp/app.rs"));
        assert!(uri_to_path("https://example.com/a.ts").is_none());
    }
}
