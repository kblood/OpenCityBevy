//! The pictures the player kept: small files in a folder beside the saved games. All that is known about a picture is in its
//! own file, so nothing of it is in a saved game, and a file somebody deletes is simply gone.

use crate::{
    scene::Sight,
    snap::{Snap, read_line},
};
use oc_platform::fs;
use serde::{Deserialize, Serialize};
use std::{
    io::BufReader,
    path::{Path, PathBuf},
    sync::Arc,
};

/// The oldest goes when one more is taken.
pub const MOST: usize = 24;
/// The size a picture is kept in.
pub const SIZE: (u32, u32) = (320, 180);

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Note {
    /// The street.
    pub place: String,
    pub day: u32,
    pub hour: f32,
    pub sights: Vec<Sight>,
    pub worth: f32,
    /// Somebody hurt is in it, so it cannot be posted.
    pub shut: bool,
    /// The hearts it gets on Windowsill, once it is posted.
    pub hearts: Option<u32>,
}

impl Note {
    pub fn name(&self) -> &'static str {
        self.sights.first().copied().unwrap_or(Sight::Street).name()
    }
    /// `Day 3, 14:20`.
    pub fn when(&self) -> String {
        let minutes = (self.hour.rem_euclid(24.0) * 60.0) as u32;
        format!("Day {}, {:02}:{:02}", self.day + 1, minutes / 60, minutes % 60)
    }
}

#[derive(Clone, Debug)]
pub struct Kept {
    pub number: u32,
    pub note: Note,
    snap: Option<Arc<Snap>>,
}

/// Without a folder it keeps the pictures in memory only.
#[derive(Debug, Default)]
pub struct Album {
    folder: Option<PathBuf>,
    /// The oldest first.
    kept: Vec<Kept>,
    last: u32,
}

impl Album {
    /// Reads what each file says about itself, not the pictures.
    pub fn open(folder: &Path) -> Album {
        let mut kept: Vec<Kept> = fs::read_dir(folder)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                let number = number_of(entry.file_name().to_str()?)?;
                let line = read_line(BufReader::new(fs::File::open(entry.path()).ok()?)).ok()?;
                Some(Kept { number, note: serde_json::from_str(&line).unwrap_or_default(), snap: None })
            })
            .collect();
        kept.sort_by_key(|k| k.number);
        let last = kept.last().map_or(0, |k| k.number);
        Album { folder: Some(folder.into()), kept, last }
    }

    pub fn all(&self) -> &[Kept] {
        &self.kept
    }
    pub fn len(&self) -> usize {
        self.kept.len()
    }
    pub fn is_empty(&self) -> bool {
        self.kept.is_empty()
    }
    pub fn get(&self, number: u32) -> Option<&Kept> {
        self.kept.iter().find(|k| k.number == number)
    }

    fn path(&self, number: u32) -> Option<PathBuf> {
        Some(self.folder.as_ref()?.join(format!("photo-{number:04}.png")))
    }

    fn write(&self, number: u32, snap: &Snap, note: &Note) -> Result<(), String> {
        let Some(path) = self.path(number) else { return Ok(()) };
        let line = serde_json::to_string(note).map_err(|e| e.to_string())?;
        put(&path, &snap.png(&line)?)
    }

    /// Keeps one more and lets the oldest go. The picture is in the album even when the disk refuses it; then the second is why.
    pub fn add(&mut self, snap: Snap, note: Note) -> (u32, Result<(), String>) {
        self.last += 1;
        let number = self.last;
        let written = self.write(number, &snap, &note);
        self.kept.push(Kept { number, note, snap: Some(Arc::new(snap)) });
        while self.kept.len() > MOST {
            self.delete(self.kept[0].number);
        }
        (number, written)
    }

    pub fn delete(&mut self, number: u32) {
        self.kept.retain(|k| k.number != number);
        if let Some(path) = self.path(number)
            && let Err(e) = fs::remove_file(&path)
            && e.kind() != std::io::ErrorKind::NotFound
        {
            // It comes back at the next start, which is better than a fault now.
            eprintln!("photo {number} cannot be deleted: {e}");
        }
    }

    /// The picture itself, read from its file the first time.
    pub fn picture(&mut self, number: u32) -> Option<Arc<Snap>> {
        let path = self.path(number);
        let kept = self.kept.iter_mut().find(|k| k.number == number)?;
        if kept.snap.is_none() {
            let (snap, _) = Snap::read(&fs::read(path?).ok()?).ok()?;
            kept.snap = Some(Arc::new(snap.shrink(SIZE.0, SIZE.1)));
        }
        kept.snap.clone()
    }

    /// It was posted and will get so many hearts.
    pub fn posted(&mut self, number: u32, hearts: u32) -> Result<(), String> {
        let snap = self.picture(number).ok_or("the picture is gone")?;
        let kept = self.kept.iter_mut().find(|k| k.number == number).ok_or("the picture is gone")?;
        kept.note.hearts = Some(hearts);
        let note = kept.note.clone();
        self.write(number, &snap, &note)
    }

    /// How many of the last six posted pictures were about the same as this one.
    pub fn repeats(&self, note: &Note) -> usize {
        let posted = self.kept.iter().rev().filter(|k| k.note.hearts.is_some()).take(6);
        posted.filter(|k| k.note.sights.first() == note.sights.first()).count()
    }
}

/// Writes a file whole or not at all: a full disk leaves neither half a picture under the real name nor the half beside it.
pub fn put(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let half = path.with_extension("part");
    fs::create_dir_all(path.parent().unwrap_or(Path::new(".")))
        .and_then(|()| fs::write(&half, bytes))
        .and_then(|()| fs::rename(&half, path))
        .map_err(|e| {
            let _ = fs::remove_file(&half);
            e.to_string()
        })
}

fn number_of(file: &str) -> Option<u32> {
    file.strip_prefix("photo-")?.strip_suffix(".png")?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh folder in the build folder, gone at the end.
    struct Folder(PathBuf);
    impl Folder {
        fn new(name: &str) -> Folder {
            let path = std::env::temp_dir().join(format!("oc-camera-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            Folder(path)
        }
        fn files(&self) -> usize {
            fs::read_dir(&self.0).map_or(0, |d| d.count())
        }
    }
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn note(day: u32) -> Note {
        Note { place: "Ledger High Street".into(), day, hour: 14.34, sights: vec![Sight::Car], worth: 12.0, ..Default::default() }
    }

    #[test]
    fn the_album_keeps_its_cap_and_comes_back_from_the_files() {
        let folder = Folder::new("cap");
        let mut album = Album::open(&folder.0);
        assert!(album.is_empty());
        for day in 0..MOST as u32 + 3 {
            let (number, written) = album.add(Snap::new(8, 4), note(day));
            assert_eq!((number, written), (day + 1, Ok(())));
        }
        assert_eq!((album.len(), folder.files()), (MOST, MOST), "the oldest went, on the disk too");
        assert_eq!(album.all()[0].number, 4);
        album.posted(5, 77).unwrap();
        album.delete(6);
        fs::write(folder.0.join("photo-9999.png"), b"broken").unwrap();

        let mut again = Album::open(&folder.0);
        assert_eq!(again.len(), MOST - 1, "neither the deleted nor the broken one");
        assert_eq!(again.get(5).unwrap().note, Note { hearts: Some(77), ..note(4) });
        assert_eq!(again.picture(5).as_deref(), Some(&Snap::new(8, 4)));
        assert_eq!(again.add(Snap::new(8, 4), note(1)).0, MOST as u32 + 4, "numbers are not used twice");
    }

    #[test]
    fn what_cannot_be_written_leaves_nothing_behind() {
        let folder = Folder::new("half");
        // A folder with something in it stands where the picture should go.
        let path = folder.0.join("photo-0001.png");
        fs::create_dir_all(path.join("in the way")).unwrap();
        assert!(put(&path, b"a picture").is_err());
        assert_eq!(folder.files(), 1, "no half");
        put(&folder.0.join("photo-0002.png"), b"a picture").unwrap();
        assert_eq!(folder.files(), 2);
    }

    #[test]
    fn a_note_reads_well_and_repeats_are_counted() {
        assert_eq!((note(3).when().as_str(), note(3).name()), ("Day 4, 14:20", "A car"));
        let mut album = Album::default();
        for _ in 0..3 {
            let n = album.add(Snap::new(2, 2), note(1)).0;
            assert_eq!(album.repeats(&note(1)), n as usize - 1);
            album.posted(n, 5).unwrap();
        }
        assert_eq!(album.repeats(&Note { sights: vec![Sight::Fog], ..note(1) }), 0);
    }
}
