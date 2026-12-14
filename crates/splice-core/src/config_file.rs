//! Settings-type files in RON (Rusty Object Notation). Files written as
//! JSON by older versions are read once, rewritten as RON and kept next to
//! it as `<name>.json.bak`.

use serde::de::DeserializeOwned;
use serde::Serialize;
use std::path::{Path, PathBuf};

/// `dir/<stem>.ron`.
pub fn path(dir: &Path, stem: &str) -> PathBuf {
    dir.join(format!("{stem}.ron"))
}

/// Reads `dir/<stem>.ron`; if there is none, migrates `dir/<stem>.json`.
/// `None` when neither exists or the file can't be read.
pub fn load<T: Serialize + DeserializeOwned>(dir: &Path, stem: &str) -> Option<T> {
    if let Ok(text) = std::fs::read_to_string(path(dir, stem)) {
        return ron::from_str(&text).ok();
    }
    let old = dir.join(format!("{stem}.json"));
    let value: T = serde_json::from_str(&std::fs::read_to_string(&old).ok()?).ok()?;
    if save(dir, stem, &value).is_ok() {
        let _ = std::fs::rename(&old, dir.join(format!("{stem}.json.bak")));
    }
    Some(value)
}

/// Writes `dir/<stem>.ron` (via a temporary file, so a crash never leaves a
/// half-written file behind).
pub fn save<T: Serialize>(dir: &Path, stem: &str, value: &T) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let text = to_string(value)?;
    let tmp = dir.join(format!("{stem}.ron.tmp"));
    std::fs::write(&tmp, text)?;
    std::fs::rename(tmp, path(dir, stem))
}

/// Pretty RON, as written to disk.
pub fn to_string<T: Serialize>(value: &T) -> std::io::Result<String> {
    let pretty = ron::ser::PrettyConfig::new().indentor("  ".to_string()).new_line("\n".to_string()).struct_names(false);
    ron::ser::to_string_pretty(value, pretty).map_err(std::io::Error::other)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Serialize, Deserialize, Debug, PartialEq, Default)]
    struct Conf {
        name: String,
        n: u32,
        #[serde(default)]
        on: bool,
    }

    #[test]
    fn migrates_json_once() {
        let dir = std::env::temp_dir().join(format!("splice-config-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("conf.json"), r#"{ "name": "a", "n": 3 }"#).unwrap();
        let c: Conf = load(&dir, "conf").unwrap();
        assert_eq!(c, Conf { name: "a".into(), n: 3, on: false });
        assert!(path(&dir, "conf").exists());
        assert!(!dir.join("conf.json").exists());
        assert!(dir.join("conf.json.bak").exists());
        save(&dir, "conf", &Conf { on: true, ..c }).unwrap();
        let again: Conf = load(&dir, "conf").unwrap();
        assert!(again.on);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
