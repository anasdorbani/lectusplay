//! What a sound file says about itself: title, artists, album. Read here and not by ffprobe, which would take a process for each song.

use crate::convert::{Inside, Stream, What};
use lofty::config::ParseOptions;
use lofty::file::{AudioFile, FileType, TaggedFile, TaggedFileExt};
use lofty::mp4::{Mp4Codec, Mp4File};
use lofty::ogg::OpusFile;
use lofty::picture::PictureType;
use lofty::probe::Probe;
use lofty::tag::{ItemKey, Tag};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::{BufReader, Seek};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::LazyLock;

/// As the file has them; empty for what it does not say.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tags {
    pub title: String,
    pub sort: String,
    pub artists: Vec<String>,
    pub album: String,
    pub album_sort: String,
    pub album_artists: Vec<String>,
    /// Of the first album artist: "Example, Ada".
    pub artist_sort: String,
    pub disc: i32,
    pub track: i32,
    /// "1999" or "1999-05-03"
    pub date: String,
    pub genres: Vec<String>,
    pub composers: Vec<String>,
    /// It says that the album is by several people.
    pub various: bool,
    /// In dB, for -18 LUFS.
    pub gain: Option<f32>,
    pub album_gain: Option<f32>,
    pub words: bool,
    /// There is a cover in it. Only looked for in one song of an album.
    pub cover: bool,
    pub ids: BTreeMap<String, String>,
    /// Of books, which have their series in `album`, its number in `track`, and who reads in `composers`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub about: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub publisher: String,
}

/// The names ffprobe has for what is wanted; the first that a file has counts.
const NAMES: [(ItemKey, &str); 29] = [
    (ItemKey::TrackTitle, "title"),
    (ItemKey::TrackTitleSortOrder, "title-sort"),
    (ItemKey::TrackArtists, "artists"),
    (ItemKey::TrackArtist, "artist"),
    (ItemKey::AlbumTitle, "album"),
    (ItemKey::AlbumTitleSortOrder, "album-sort"),
    (ItemKey::AlbumArtist, "album_artist"),
    (ItemKey::AlbumArtistSortOrder, "album_artist-sort"),
    (ItemKey::DiscNumber, "disc"),
    (ItemKey::TrackNumber, "track"),
    (ItemKey::OriginalReleaseDate, "originaldate"),
    (ItemKey::RecordingDate, "date"),
    (ItemKey::ReleaseDate, "releasedate"),
    (ItemKey::Year, "year"),
    (ItemKey::Genre, "genre"),
    (ItemKey::Composer, "composer"),
    (ItemKey::FlagCompilation, "compilation"),
    (ItemKey::ReplayGainTrackGain, "replaygain_track_gain"),
    (ItemKey::ReplayGainAlbumGain, "replaygain_album_gain"),
    (ItemKey::Lyrics, "lyrics"),
    (ItemKey::UnsyncLyrics, "unsyncedlyrics"),
    (ItemKey::MusicBrainzRecordingId, "musicbrainz_trackid"),
    (ItemKey::MusicBrainzReleaseId, "musicbrainz_albumid"),
    (ItemKey::MusicBrainzReleaseGroupId, "musicbrainz_releasegroupid"),
    (ItemKey::MusicBrainzArtistId, "musicbrainz_artistid"),
    (ItemKey::MusicBrainzReleaseArtistId, "musicbrainz_albumartistid"),
    (ItemKey::Description, "description"),
    (ItemKey::Comment, "comment"),
    (ItemKey::Publisher, "publisher"),
];

pub type Fault = Box<dyn std::error::Error>;

/// Nothing a file says may stop the program.
pub fn careful<T>(path: &Path, f: impl FnOnce(&Path) -> Result<T, Fault>) -> Option<T> {
    catch_unwind(AssertUnwindSafe(|| f(path).ok())).ok().flatten()
}

/// The kind, the tags, the codec where the kind does not say it, and what else was found.
type Opened = (FileType, TaggedFile, Option<&'static str>, Vec<(String, String)>);
fn open(path: &Path, cover: bool) -> Result<Opened, Fault> {
    let o = ParseOptions::new().read_cover_art(cover);
    let p = Probe::open(path)?.options(o).guess_file_type()?;
    let kind = p.file_type().ok_or("no sound")?;
    let mut r: BufReader<_> = p.into_inner();
    r.rewind()?;
    Ok(match kind {
        FileType::Mp4 => {
            let f = Mp4File::read_from(&mut r, o)?;
            let codec = match f.properties().codec() {
                Some(Mp4Codec::AAC) => "aac",
                Some(Mp4Codec::ALAC) => "alac",
                Some(Mp4Codec::MP3) => "mp3",
                Some(Mp4Codec::FLAC) => "flac",
                // Such as Dolby: ffprobe knows more.
                _ => return Err("another codec".into()),
            };
            (kind, f.into(), Some(codec), vec![])
        }
        FileType::Opus => {
            let f = OpusFile::read_from(&mut r, o)?;
            // The loudness Opus files have: in 256ths of a dB, and for -23 LUFS.
            let gain = |k: &str| f.vorbis_comments().get(k).and_then(|v| v.trim().parse::<f32>().ok()).map(|v| format!("{} dB", v / 256.0 + 5.0));
            let more = [("R128_TRACK_GAIN", "replaygain_track_gain"), ("R128_ALBUM_GAIN", "replaygain_album_gain")].iter().filter_map(|(k, n)| Some((n.to_string(), gain(k)?))).collect();
            (kind, f.into(), Some("opus"), more)
        }
        _ => (kind, Probe::with_file_type(r, kind).options(o).read()?, None, vec![]),
    })
}

/// The best kind of tag first: ID3v1 cuts off long names.
fn all_of(f: &TaggedFile) -> impl Iterator<Item = &Tag> {
    let first = f.primary_tag_type();
    f.tags().iter().filter(move |t| t.tag_type() == first).chain(f.tags().iter().filter(move |t| t.tag_type() != first))
}

/// What is in the file. None for one this cannot read: then ffprobe has to.
pub fn read(path: &Path) -> Option<(Inside, Tags)> {
    careful(path, |path| {
        let (kind, f, codec, mut said) = open(path, false)?;
        let p = f.properties();
        let (container, usual) = match kind {
            FileType::Mpeg => ("mp3", "mp3"),
            FileType::Flac => ("flac", "flac"),
            FileType::Mp4 => ("mp4", "aac"),
            FileType::Vorbis => ("ogg", "vorbis"),
            FileType::Opus => ("ogg", "opus"),
            FileType::Speex => ("ogg", "speex"),
            FileType::Aac => ("aac", "aac"),
            FileType::Ape => ("ape", "ape"),
            FileType::Mpc => ("mpc", "musepack8"),
            FileType::WavPack => ("wv", "wavpack"),
            // How the numbers in them are written only ffprobe knows; without it this is what most have.
            FileType::Wav if p.bit_depth() == Some(24) => ("wav", "pcm_s24le"),
            FileType::Wav => ("wav", "pcm_s16le"),
            FileType::Aiff if p.bit_depth() == Some(24) => ("aiff", "pcm_s24be"),
            FileType::Aiff => ("aiff", "pcm_s16be"),
            _ => return Err("another kind".into()),
        };
        let channels = p.channels().unwrap_or(2);
        let layout = ["", "mono", "stereo", "", "", "", "5.1", "", "7.1"].get(channels as usize).copied().unwrap_or("");
        let bits = |b: Option<u32>| b.unwrap_or(0) as u64 * 1000;
        let sound = Stream {
            what: What::Audio,
            codec: codec.unwrap_or(usual).into(),
            channels,
            layout: layout.into(),
            rate: p.sample_rate().unwrap_or(0),
            bits: p.bit_depth().unwrap_or(0),
            bitrate: bits(p.audio_bitrate()),
            default: true,
            ..Stream::default()
        };
        let i = Inside { container: container.into(), ms: p.duration().as_millis() as u64, bitrate: bits(p.overall_bitrate()), streams: vec![sound], ..Inside::default() };
        for (key, name) in NAMES {
            if let Some(t) = all_of(&f).find(|t| t.get_string(key).is_some_and(|s| !s.trim().is_empty())) {
                said.extend(t.get_strings(key).map(|s| (name.to_string(), s.to_string())));
            }
        }
        Ok((i, Tags::of(&said)))
    })
}

/// The cover in a file.
pub fn cover(path: &Path) -> Option<Vec<u8>> {
    careful(path, |path| {
        let f = open(path, true)?.1;
        let all = || all_of(&f).flat_map(|t| t.pictures());
        let p = all().find(|p| p.pic_type() == PictureType::CoverFront).or_else(|| all().next()).ok_or("no cover")?;
        Ok(p.data().to_vec())
    })
}

/// The words of a song in the file.
pub fn words(path: &Path) -> Option<String> {
    careful(path, |path| {
        let f = open(path, false)?.1;
        let w = [ItemKey::Lyrics, ItemKey::UnsyncLyrics].into_iter().find_map(|k| all_of(&f).find_map(|t| t.get_string(k)).map(String::from));
        Ok(w.ok_or("no words")?)
    })
}

static PEOPLE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\s*[;\x00]\s*|\s+/\s+|\s*[\s(\[](?:feat\.?|ft\.|featuring)\s+").expect("people"));
static GENRE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\(?(\d{1,3})\)?$").expect("genre"));

fn each<'a>(l: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for s in l {
        let s = s.trim();
        // What stood in brackets lost the first of them.
        let s = if s.ends_with([')', ']']) && !s.contains(['(', '[']) { s[..s.len() - 1].trim_end() } else { s };
        if !s.is_empty() && !out.iter().any(|o| o == s) && out.len() < 30 {
            out.push(s.chars().take(300).collect());
        }
    }
    out
}

impl Tags {
    /// From names and values as ffprobe has them; one name can be there several times.
    pub fn of(said: &[(String, String)]) -> Tags {
        let all = |n: &'static str| said.iter().filter(move |x| x.0 == n).map(|x| x.1.as_str());
        let one = |n: &'static str| all(n).map(str::trim).find(|v| !v.is_empty()).unwrap_or("").chars().take(500).collect::<String>();
        let people = |n: &'static str| each(all(n).flat_map(|v| PEOPLE.split(v)));
        // "3/12"
        let number = |n: &'static str| one(n).split(|c: char| !c.is_ascii_digit()).next().and_then(|d| d.parse::<i32>().ok()).filter(|n| (1..10_000).contains(n)).unwrap_or(0);
        let gain = |n: &'static str| one(n).split_whitespace().next().and_then(|v| v.replace(',', ".").parse::<f32>().ok()).filter(|v| v.is_finite() && v.abs() < 60.0);
        let date = ["originaldate", "date", "releasedate", "year"].iter().map(|n| one(n)).find(|d| year(d) > 0).unwrap_or_default();
        let genres = each(all("genre").flat_map(|v| v.split([';', ',', '\0'])).flat_map(|v| v.split(" / ")).map(|g| {
            let g = g.trim();
            GENRE.captures(g).and_then(|c| lofty::id3::v1::GENRES.get(c[1].parse::<usize>().ok()?).copied()).unwrap_or(g)
        }));
        let mut ids = BTreeMap::new();
        for (n, to) in [
            ("musicbrainz_trackid", "musicbrainz"),
            ("musicbrainz_albumid", "musicbrainzalbum"),
            ("musicbrainz_releasegroupid", "musicbrainzgroup"),
            ("musicbrainz_artistid", "musicbrainzartist"),
            ("musicbrainz_albumartistid", "musicbrainzalbumartist"),
        ] {
            let v = one(n);
            let v = v.split([';', '/', '\0']).next().unwrap_or("").trim();
            if v.len() == 36 {
                ids.insert(to.to_string(), v.to_string());
            }
        }
        let artists = each(all("artists").flat_map(|v| v.split([';', '\0'])));
        Tags {
            title: one("title"),
            sort: one("title-sort"),
            artists: if artists.is_empty() { people("artist") } else { artists },
            album: one("album"),
            album_sort: one("album-sort"),
            album_artists: each(all("album_artist").flat_map(|v| v.split([';', '\0'])).flat_map(|v| v.split(" / "))),
            artist_sort: one("album_artist-sort"),
            disc: number("disc"),
            track: number("track"),
            date: date.get(..10).filter(|d| year(d) > 0 && crate::nfo::day(d).is_some()).map_or_else(|| date.chars().take(4).collect(), String::from),
            genres,
            composers: people("composer"),
            various: matches!(one("compilation").as_str(), "1" | "true" | "yes"),
            gain: gain("replaygain_track_gain"),
            album_gain: gain("replaygain_album_gain"),
            words: said.iter().any(|x| (x.0.starts_with("lyrics") || x.0 == "unsyncedlyrics") && !x.1.trim().is_empty()),
            cover: false,
            ids,
            about: ["description", "synopsis", "comment"].iter().filter_map(|n| said.iter().find(|x| x.0 == *n)).map(|x| x.1.trim()).find(|v| v.len() > 40).unwrap_or("").chars().take(5000).collect(),
            publisher: one("publisher"),
        }
    }
    pub fn year(&self) -> Option<i32> {
        Some(year(&self.date)).filter(|y| *y > 0)
    }
}
fn year(d: &str) -> i32 {
    d.get(..4).and_then(|y| y.parse().ok()).filter(|y| (1000..2200).contains(y)).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(l: &[(&str, &str)]) -> Tags {
        Tags::of(&l.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<Vec<_>>())
    }

    #[test]
    fn what_tags_say() {
        let t = of(&[
            ("title", " The Pier "),
            ("artist", "Ada Example feat. Bo Example (ft. Cy)"),
            ("album_artist", "Ada Example"),
            ("disc", "2/3"),
            ("track", "07/12"),
            ("date", "2004"),
            ("originaldate", "1984-05-03"),
            ("genre", "(17)"),
            ("genre", "Folk; Jazz / Blues"),
            ("replaygain_track_gain", "-7,50 dB"),
            ("replaygain_album_gain", "nan"),
            ("compilation", "0"),
            ("lyrics-eng", "Fog"),
            ("musicbrainz_albumid", "short"),
        ]);
        assert_eq!((t.title.as_str(), t.disc, t.track, t.date.as_str(), t.year()), ("The Pier", 2, 7, "1984-05-03", Some(1984)));
        assert_eq!(t.artists, ["Ada Example", "Bo Example", "Cy"]);
        assert_eq!(t.genres, ["Rock", "Folk", "Jazz", "Blues"]);
        assert_eq!((t.gain, t.album_gain, t.various, t.words, t.ids.len()), (Some(-7.5), None, false, true, 0));
        // Names with such signs in them stay whole.
        assert_eq!(of(&[("artist", "AC/DC")]).artists, ["AC/DC"]);
        assert_eq!(of(&[("artist", "Lamps, Fog & Sons (UK)")]).artists, ["Lamps, Fog & Sons (UK)"]);
        assert_eq!(of(&[("artists", "A / B"), ("artists", "C"), ("artist", "x")]).artists, ["A / B", "C"]);
        for odd in ["", "é", "199", "99999", "abcé-ü", "19\u{e9}9-01-01", "2004-99", "0000-00-00"] {
            let t = of(&[("date", odd), ("track", odd), ("genre", odd), ("replaygain_track_gain", odd)]);
            assert!(t.date.is_empty() || t.year().is_some(), "{odd}");
        }
    }

    #[test]
    fn strange_files() {
        let p = std::env::temp_dir().join(format!("lp-tags-{}", std::process::id()));
        // Beginnings of real files, and then nonsense.
        for head in [
            &b"ID3\x04\x00\x00\x7f\x7f\x7f\x7f"[..],
            b"fLaC\x00\xff\xff\xff",
            b"OggS\x00\x02",
            b"\x00\x00\x00\x20ftypM4A ",
            b"RIFF\xff\xff\xff\xffWAVEfmt \xff\xff\xff\xff",
            b"\xff\xfb\x90\x64",
            b"wvpk",
            b"MAC ",
            b"",
        ] {
            for fill in [0u8, 0xff, 0x41] {
                let mut b = head.to_vec();
                b.resize(head.len() + 3000, fill);
                std::fs::write(&p, &b).unwrap();
                let _ = (read(&p), cover(&p), words(&p));
            }
        }
        let _ = std::fs::remove_file(&p);
        assert!(read(&p).is_none());
    }
}
