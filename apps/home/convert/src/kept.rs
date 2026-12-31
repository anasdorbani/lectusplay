//! What was made ahead of time, on the disk: a folder for each file, with its pictures, what was heard, and `kept.json`, which says what there is.

use crate::marks::Heard;
use crate::*;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Kept {
    /// Of the film it was made from. Another film in its place begins anew.
    pub size: u64,
    pub changed: i64,
    pub tiles: Option<Tiles>,
    /// The numbers of the chapters that have a picture.
    pub chapters: Option<Vec<u32>>,
    /// Which episodes it was compared with, and what was found.
    pub with: Option<u64>,
    pub marks: Vec<Found>,
    /// Of a song that was measured: by how many dB to make it louder.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loud: Option<Loud>,
    /// What the pictures take on the disk.
    pub bytes: u64,
    pub no_pictures: Fail,
    pub no_marks: Fail,
    pub no_loud: Fail,
    /// Seconds since 1970, when nobody knew this film any more; 0 for one that is there.
    pub gone: i64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Loud {
    /// None for silence.
    pub gain: Option<f32>,
}

/// Something that did not work is tried again after a day, a week, and then each month.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Fail {
    pub tries: u32,
    pub again: i64,
    pub words: String,
}
pub(crate) const DAY: i64 = 24 * 3600;
impl Fail {
    pub fn add(&mut self, now: i64, words: String) {
        self.again = now + DAY * [1, 7, 30][self.tries.min(2) as usize];
        self.tries = self.tries.saturating_add(1);
        self.words = words;
    }
}

const SOUND: &[u8] = b"LectusPlay sound 1\n";

/// Only numbers become names of folders.
pub(crate) fn folder(dir: &Path, key: &str) -> Option<PathBuf> {
    ((8..=64).contains(&key.len()) && key.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))).then(|| dir.join(&key[..2]).join(key))
}

impl Kept {
    pub fn read(at: &Path) -> Kept {
        fs::read(at.join("kept.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }
    pub fn write(&self, at: &Path) -> Result<(), String> {
        fs::create_dir_all(at).map_err(|e| e.to_string())?;
        files::write(&at.join("kept.json"), &serde_json::to_vec(self).unwrap_or_default())
    }
}

/// What was heard, 32 bits for each step and 0 for silence.
pub(crate) fn write_heard(at: &Path, h: &Heard) -> Result<(), String> {
    fs::create_dir_all(at).map_err(|e| e.to_string())?;
    let mut b = SOUND.to_vec();
    b.extend(h.sound.to_le_bytes());
    for p in [&h.first, &h.last] {
        b.extend(p.as_ref().map_or(u32::MAX, |p| p.len() as u32).to_le_bytes());
        b.extend(p.iter().flatten().flat_map(|x| x.unwrap_or(0).to_le_bytes()));
    }
    b.extend(serde_json::to_vec(&h.written).unwrap_or_default());
    files::write(&at.join("heard"), &b)
}

pub(crate) fn read_heard(at: &Path) -> Option<Heard> {
    let b = fs::read(at.join("heard")).ok()?;
    let mut l = b.strip_prefix(SOUND)?;
    let number = |l: &mut &[u8]| {
        let (n, rest) = l.split_first_chunk::<4>()?;
        *l = rest;
        Some(u32::from_le_bytes(*n))
    };
    let mut h = Heard { sound: number(&mut l)?, ..Heard::default() };
    for p in [&mut h.first, &mut h.last] {
        let n = number(&mut l)?;
        if n != u32::MAX {
            let (own, rest) = l.split_at_checked((n as usize).checked_mul(4)?)?;
            *p = Some(own.as_chunks::<4>().0.iter().map(|x| Some(u32::from_le_bytes(*x)).filter(|x| *x != 0)).collect());
            l = rest;
        }
    }
    h.written = serde_json::from_slice(l).ok()?;
    Some(h)
}

/// How much there is in it.
pub(crate) fn size(at: &Path) -> u64 {
    fs::read_dir(at).into_iter().flatten().flatten().filter_map(|f| f.metadata().ok()).map(|m| m.len()).sum()
}
