//! Files in memory, by their whole path with `/` between the parts. A folder is there as long as a file is in it.
//!
//! They come in packs: the four letters `OCP1`, the number of files, for each file the length of its name, the name and its length,
//! then all files one after the other. Numbers are 32 bits, the lowest byte first. `tools/build-web.mjs` writes them.

use std::{collections::BTreeMap, path::Path, sync::Arc};

/// The bytes of one file: a piece of the pack it came in, so that a pack is in memory only once.
#[derive(Clone, Debug)]
struct Piece {
    of: Arc<[u8]>,
    from: usize,
    long: usize,
}

#[derive(Debug, Default)]
pub struct Store {
    files: BTreeMap<String, Piece>,
}

/// The name of a path in the store: without `.` and `..`, and without a slash at either end.
pub fn name(path: &Path) -> String {
    let mut parts: Vec<&str> = Vec::new();
    let text = path.to_str().unwrap_or_default();
    for part in text.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => drop(parts.pop()),
            part => parts.push(part),
        }
    }
    parts.join("/")
}

impl Store {
    pub const fn new() -> Store {
        Store { files: BTreeMap::new() }
    }

    pub fn put(&mut self, name: &str, bytes: Vec<u8>) {
        let long = bytes.len();
        self.files.insert(name.into(), Piece { of: bytes.into(), from: 0, long });
    }

    /// Takes in a whole pack and says how many files it had. Their names begin at `under`.
    pub fn unpack(&mut self, under: &str, pack: Vec<u8>) -> Result<usize, String> {
        let pack: Arc<[u8]> = pack.into();
        let short = || "a pack ends too early".to_string();
        let number = |at: usize| -> Result<usize, String> {
            let four = pack.get(at..at + 4).ok_or_else(short)?;
            Ok(u32::from_le_bytes([four[0], four[1], four[2], four[3]]) as usize)
        };
        if pack.get(..4) != Some(b"OCP1") {
            return Err("not a pack".into());
        }
        let count = number(4)?;
        let (mut at, mut listed) = (8, Vec::new());
        for _ in 0..count {
            let letters = number(at)?;
            let text = pack.get(at + 4..at + 4 + letters).ok_or_else(short)?;
            let text = std::str::from_utf8(text).map_err(|e| e.to_string())?;
            listed.push((name(&Path::new(under).join(text)), number(at + 4 + letters)?));
            at += 8 + letters;
        }
        for (name, long) in listed {
            if at + long > pack.len() {
                return Err(short());
            }
            self.files.insert(name, Piece { of: pack.clone(), from: at, long });
            at += long;
        }
        Ok(count)
    }

    pub fn get(&self, name: &str) -> Option<&[u8]> {
        self.files.get(name).map(|p| &p.of[p.from..p.from + p.long])
    }

    pub fn remove(&mut self, name: &str) -> bool {
        self.files.remove(name).is_some()
    }

    /// Lets go of a folder with all that is in it. The memory is free when nothing of its pack is left.
    pub fn forget(&mut self, folder: &str) {
        let inside = format!("{folder}/");
        self.files.retain(|name, _| !name.starts_with(&inside));
    }

    pub fn is_dir(&self, folder: &str) -> bool {
        let inside = format!("{folder}/");
        folder.is_empty() || self.files.range(inside.clone()..).next().is_some_and(|(name, _)| name.starts_with(&inside))
    }

    /// What lies in a folder itself: names without the folder, each once, in their order.
    pub fn list(&self, folder: &str) -> Vec<String> {
        let inside = if folder.is_empty() { String::new() } else { format!("{folder}/") };
        let below = self.files.range(inside.clone()..).map_while(|(name, _)| name.strip_prefix(&inside));
        let mut names: Vec<String> = below.map(|rest| rest.split('/').next().unwrap_or(rest).to_string()).collect();
        names.dedup();
        names
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut out = b"OCP1".to_vec();
        out.extend((files.len() as u32).to_le_bytes());
        for (name, bytes) in files {
            out.extend((name.len() as u32).to_le_bytes());
            out.extend(name.as_bytes());
            out.extend((bytes.len() as u32).to_le_bytes());
        }
        files.iter().for_each(|(_, bytes)| out.extend(*bytes));
        out
    }

    #[test]
    fn a_pack_becomes_files_and_folders() {
        let mut store = Store::new();
        let bytes = pack(&[("missions/a.json", b"one"), ("missions/work/jobs.json", b""), ("missions/b.json", b"three")]);
        assert_eq!(store.unpack("assets", bytes), Ok(3));
        assert_eq!(store.get("assets/missions/b.json"), Some(&b"three"[..]));
        assert_eq!(store.get("assets/missions/work/jobs.json"), Some(&b""[..]));
        assert_eq!(store.list("assets/missions"), ["a.json", "b.json", "work"]);
        assert_eq!(store.list(""), ["assets"]);
        assert!(store.is_dir("assets/missions/work") && !store.is_dir("assets/miss") && !store.is_dir("assets/missions/a.json"));
        store.forget("assets/missions/work");
        assert!(!store.is_dir("assets/missions/work") && store.get("assets/missions/a.json").is_some());
    }

    #[test]
    fn a_broken_pack_is_refused() {
        let whole = pack(&[("a", b"12345"), ("b", b"6")]);
        for end in 0..whole.len() {
            assert!(Store::new().unpack("", whole[..end].to_vec()).is_err(), "{end}");
        }
        assert!(Store::new().unpack("", whole).is_ok());
    }

    #[test]
    fn a_name_is_the_same_however_it_is_written() {
        for path in ["assets/sky/a.wesl", "/assets/sky/a.wesl", "assets/./sky//a.wesl", "assets/sound/../sky/a.wesl", "assets\\sky\\a.wesl"]
        {
            assert_eq!(name(Path::new(path)), "assets/sky/a.wesl");
        }
    }
}
