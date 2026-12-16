//! Logical path normalisation. Every path inside the VFS is relative,
//! forward-slash separated, without `.`/`..` segments and case-preserving.

/// Normalises a path to the canonical VFS form (`a/b/c.ext`).
pub fn normalize(path: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    for seg in path.split(['/', '\\']) {
        match seg {
            "" | "." => {}
            ".." => {
                out.pop();
            }
            s => out.push(s),
        }
    }
    out.join("/")
}

/// Returns the extension (without dot) of a logical path, lower-cased.
pub fn extension(path: &str) -> Option<String> {
    let name = path.rsplit('/').next()?;
    let (_, ext) = name.rsplit_once('.')?;
    Some(ext.to_ascii_lowercase())
}

/// Replaces the extension of a logical path.
pub fn with_extension(path: &str, ext: &str) -> String {
    let (dir, name) = match path.rsplit_once('/') {
        Some((d, n)) => (Some(d), n),
        None => (None, path),
    };
    let stem = name.rsplit_once('.').map(|(s, _)| s).unwrap_or(name);
    match dir {
        Some(d) => format!("{d}/{stem}.{ext}"),
        None => format!("{stem}.{ext}"),
    }
}

/// Parent directory of a logical path ("" for top level).
pub fn parent(path: &str) -> &str {
    path.rsplit_once('/').map(|(d, _)| d).unwrap_or("")
}

/// Joins a directory and a relative path and normalises the result.
pub fn join(dir: &str, rel: &str) -> String {
    if dir.is_empty() { normalize(rel) } else { normalize(&format!("{dir}/{rel}")) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes() {
        assert_eq!(normalize("./a\\b/../c//d.png"), "a/c/d.png");
        assert_eq!(with_extension("x/y/logo.svg", "d89tex"), "x/y/logo.d89tex");
        assert_eq!(with_extension("logo", "d89tex"), "logo.d89tex");
        assert_eq!(extension("x/Y.PNG").as_deref(), Some("png"));
        assert_eq!(join("video/intro", "frames/00001.png"), "video/intro/frames/00001.png");
    }
}
