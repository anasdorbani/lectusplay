//! What goes with a title: the music of its page, a short film before it, and subtitles somebody brought.

use crate::edit::NOT_THERE;
use crate::hand::Said;
use crate::known::sum;
use crate::settings::write_whole;
use crate::{Beside, Done, Item, Library, lock, nfo, now};
use lectusplay_core::{LANGUAGE_CODES, language_of_code};
use lectusplay_know::Sort;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Larger ones are no text.
const LARGEST: usize = 4 << 20;
/// So many can be brought for one file.
const MOST: usize = 20;

/// "srt", "ass" or "vtt", by what is in it and not by its name.
fn codec_of(b: &[u8]) -> Option<&'static str> {
    let s = nfo::text_of(b);
    let s = s.trim_start();
    let time = |l: &str| l.contains("-->") && l.contains(':') && l.trim_start().starts_with(|c: char| c.is_ascii_digit());
    if s.starts_with("WEBVTT") {
        Some("vtt")
    } else if s.starts_with("[Script Info]") && s.contains("Dialogue:") {
        Some("ass")
    } else {
        s.lines().take(200).any(time).then_some("srt")
    }
}

impl Library {
    /// What plays softly on the page of a title: songs and short films that lie beside it; for a season or an episode those of its show. Nothing while this is off.
    pub fn themes(&self, id: &str) -> Vec<Arc<Item>> {
        let s = self.shelf();
        let Some(i) = s.find(id).filter(|_| self.settings().themes) else { return vec![] };
        let of = |id: &str| s.within(id).filter(|e| e.extra == "theme").cloned().collect::<Vec<_>>();
        let own = of(&i.id);
        if own.is_empty() && !i.show.is_empty() { of(&i.show) } else { own }
    }

    /// The short film before this one: any of the folder the owner named, another one each time. None before episodes, videos and extras, or while there is no such folder.
    /// `may`: whether this person may see it.
    pub fn before(&self, id: &str, may: impl Fn(&Item) -> bool) -> Option<Arc<Item>> {
        let (s, folder) = (self.shelf(), self.settings().before);
        s.find(id).filter(|i| i.sort == Sort::Movie && i.folder != folder && !folder.is_empty())?;
        let good = |i: &&Arc<Item>| i.folder == folder && matches!(i.sort, Sort::Movie | Sort::Video) && i.files.first().is_some_and(|f| f.broken.is_empty()) && may(i);
        let l: Vec<&Arc<Item>> = s.items.iter().filter(good).collect();
        let mut b = [0; 4];
        getrandom::getrandom(&mut b).ok()?;
        l.get(u32::from_le_bytes(b) as usize % l.len().max(1)).map(|i| Arc::clone(i))
    }

    // ---- subtitles

    /// Keeps subtitles somebody brought or chose for a file, in the data of Home: the folder of the film is not touched. They stand among those beside the file.
    pub fn bring_words(&self, id: &str, file: &str, language: &str, title: &str, bytes: &[u8]) -> Result<Beside, String> {
        let i = self.item(id)?;
        let f = i.file(file).filter(|f| !file.is_empty() && f.id.starts_with(&file.replace('-', ""))).ok_or(NOT_THERE)?;
        if !matches!(i.sort, Sort::Movie | Sort::Episode | Sort::Video | Sort::Extra) {
            return Err("Only films and videos have subtitles.".into());
        }
        let codec = Some(bytes).filter(|b| b.len() <= LARGEST).and_then(codec_of).ok_or("These are no subtitles LectusPlay can read. SRT, ASS and WebVTT work.")?;
        let n = language_of_code(language) as usize;
        if n == 0 && !language.is_empty() || title.len() > 200 {
            return Err("The language is written like \"en\".".into());
        }
        let name = format!("{}.{codec}", &sum(bytes)[..32]);
        let b = Beside {
            way: format!("data:{name}"),
            codec: codec.into(),
            language: if n == 0 { String::new() } else { LANGUAGE_CODES[n].to_lowercase() },
            title: title.trim().into(),
            ..Beside::default()
        };
        let mut l = lock(&self.known).hand.words.get(&f.id).cloned().unwrap_or_default();
        l.retain(|x| x.way != b.way);
        if l.len() >= MOST {
            return Err("There are too many already. Take one away first.".into());
        }
        let dir = self.dir.join("words");
        std::fs::create_dir_all(&dir).and_then(|()| write_whole(&dir.join(&name), bytes, false)).map_err(|_| "They could not be written. Is the disk full?")?;
        l.push(b.clone());
        self.say_words(&f.id, l)?;
        Ok(b)
    }
    /// Takes away those that were brought; what lies beside the film stays.
    pub fn drop_words(&self, id: &str, file: &str, way: &str) -> Done {
        let i = self.item(id)?;
        let f = i.file(file).ok_or(NOT_THERE)?;
        let mut l = lock(&self.known).hand.words.get(&f.id).cloned().unwrap_or_default();
        let n = l.len();
        l.retain(|x| x.way != way);
        if l.len() == n {
            return Err(NOT_THERE.into());
        }
        self.say_words(&f.id, l)?;
        // Another file may have the same.
        if !lock(&self.known).hand.words.values().flatten().any(|x| x.way == way)
            && let Some(p) = self.words_at(way)
        {
            let _ = std::fs::remove_file(p);
        }
        Ok(())
    }
    fn say_words(&self, file: &str, l: Vec<Beside>) -> Done {
        let mut k = lock(&self.known);
        k.hand.say(Said::Words(file.into(), l))?;
        k.build(now());
        drop(k);
        self.done()
    }
    /// Where brought subtitles are, by their `way`. Only names this library gave.
    pub fn words_at(&self, way: &str) -> Option<PathBuf> {
        words_in(&self.dir.join("words"), way)
    }
}
pub fn words_in(dir: &Path, way: &str) -> Option<PathBuf> {
    let n = way.strip_prefix("data:")?;
    let good = n.split_once('.').is_some_and(|(a, b)| a.len() == 32 && a.bytes().all(|c| c.is_ascii_hexdigit()) && ["srt", "ass", "vtt"].contains(&b));
    good.then(|| dir.join(n)).filter(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_subtitles_are() {
        assert_eq!(codec_of(b"\xef\xbb\xbf1\r\n00:00:01,000 --> 00:00:02,000\r\nFog.\r\n"), Some("srt"));
        assert_eq!(codec_of(b"WEBVTT\n\n00:01.000 --> 00:02.000\nFog."), Some("vtt"));
        assert_eq!(codec_of(b"[Script Info]\nTitle: x\n[Events]\nDialogue: 0,0:00:01.00"), Some("ass"));
        for bad in [&b""[..], b"<html>a --> b</html>", b"PK\x03\x04 --> :", b"\xff\xfe", b"\xff", b"Fog."] {
            assert_eq!(codec_of(bad), None);
        }
    }
}
