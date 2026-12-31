//! Pictures, subtitles and sounds that lie beside a film, by their names.

use crate::tree::{Dir, Tree, is_sound, join};
use crate::{Beside, tree};
use lectusplay_core::folder::{PICTURES, SUBS, split_name};
use lectusplay_core::{LANGUAGE_CODES, LANGUAGES, language_of_code};
use lectusplay_know::{Look, Picture};
use std::path::Path;

/// Whose pictures are wanted.
#[derive(Clone, Copy, PartialEq)]
pub enum Whose<'a> {
    /// The folder is only for this title: "poster.jpg".
    Folder,
    /// Beside others: "film-poster.jpg", "film.jpg".
    Named(&'a str),
    /// Of a season, in the folder of its show: "season01-poster.jpg".
    Season(i32),
    /// "episode-thumb.jpg", also in a folder "metadata".
    Episode(&'a str),
}

/// What such a name is a picture of, and how good a name for it that is: 0 is the best.
fn look_of(name: &str) -> Option<(Look, u32)> {
    // "fanart1", "backdrop-2", "background 3"
    let word = name.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end_matches(['-', '_', ' ', '.']);
    let n: u32 = name[word.len()..].trim_start_matches(['-', '_', ' ', '.']).parse().unwrap_or(0).min(9999);
    const LOOKS: [(&str, Look); 25] = [
        ("poster", Look::Poster),
        ("folder", Look::Poster),
        ("cover", Look::Poster),
        ("movie", Look::Poster),
        ("show", Look::Poster),
        ("default", Look::Poster),
        ("backdrop", Look::Backdrop),
        ("fanart", Look::Backdrop),
        ("background", Look::Backdrop),
        ("art", Look::Backdrop),
        ("extrafanart", Look::Backdrop),
        ("clearlogo", Look::Logo),
        ("logo", Look::Logo),
        ("banner", Look::Banner),
        ("landscape", Look::Thumb),
        ("thumb", Look::Thumb),
        ("disc", Look::Disc),
        ("discart", Look::Disc),
        ("cdart", Look::Disc),
        ("back", Look::Backdrop),
        ("keyart", Look::Poster),
        ("still", Look::Thumb),
        // Of albums and artists.
        ("front", Look::Poster),
        ("album", Look::Poster),
        ("artist", Look::Poster),
    ];
    LOOKS.iter().position(|l| l.0 == word).map(|i| (LOOKS[i].1, i as u32 * 10_000 + n))
}

fn is_picture(name: &str) -> bool {
    PICTURES.contains(&split_name(name).1.as_str())
}

/// The names of the pictures in one folder, the best for each kind first.
pub fn pictures(d: &Dir, whose: Whose) -> Vec<(Look, String)> {
    let mut l: Vec<(Look, u32, &str)> = vec![];
    let with = |stem| d.starting(stem).filter(|e| is_picture(&e.name)).map(|e| (&*e.name, split_name(&e.name).0)).collect::<Vec<_>>();
    match whose {
        Whose::Folder => l.extend(d.files.iter().filter(|e| is_picture(&e.name)).filter_map(|e| look_of(&split_name(&e.name).0.to_lowercase()).map(|(k, r)| (k, r, &*e.name)))),
        Whose::Named(stem) | Whose::Episode(stem) => {
            let episode = matches!(whose, Whose::Episode(_));
            for (name, s) in with(stem) {
                let rest = s[stem.len()..].to_lowercase();
                if rest.is_empty() {
                    l.push((Look::Poster, 5, name));
                } else if let Some((k, r)) = rest.strip_prefix(['-', '.', '_']).and_then(look_of) {
                    // The picture of an episode is a still, whatever its name.
                    l.push((if episode && k == Look::Thumb { Look::Poster } else { k }, r, name));
                }
            }
        }
        Whose::Season(n) => {
            let with = if n == 0 { "season-specials".to_string() } else { format!("season{n:02}") };
            for e in d.files.iter().filter(|e| e.name.to_lowercase().starts_with(&with) && is_picture(&e.name)) {
                let rest = split_name(&e.name).0.to_lowercase()[with.len()..].to_string();
                let is = if rest.is_empty() { Some((Look::Poster, 5)) } else { rest.strip_prefix(['-', '.', '_']).and_then(look_of) };
                l.extend(is.map(|(k, r)| (k, r, &*e.name)));
            }
        }
    }
    l.sort();
    l.into_iter().map(|x| (x.0, x.2.to_string())).collect()
}

/// All pictures of a title: beside it, and in the folders for them.
pub fn all(tree: &Tree, root: &Path, dir: &str, whose: &[Whose]) -> Vec<Picture> {
    let mut l: Vec<(Look, String)> = vec![];
    let Some(d) = tree.get(dir) else { return vec![] };
    for w in whose {
        l.extend(pictures(d, *w).into_iter().map(|(k, n)| (k, join(dir, &n))));
        let more = match w {
            Whose::Folder => "extrafanart",
            Whose::Episode(_) => "metadata",
            _ => continue,
        };
        for s in d.subs.iter().filter(|s| s.eq_ignore_ascii_case(more)) {
            let way = join(dir, s);
            let Some(x) = tree.get(&way) else { continue };
            if *w == Whose::Folder {
                l.extend(x.files.iter().filter(|e| is_picture(&e.name)).map(|e| (Look::Backdrop, join(&way, &e.name))));
            } else {
                l.extend(pictures(x, *w).into_iter().map(|(k, n)| (k, join(&way, &n))));
            }
        }
    }
    let mut had: Vec<String> = vec![];
    l.retain(|(_, w)| {
        !had.contains(w) && had.len() < 40 && {
            had.push(w.clone());
            true
        }
    });
    l.into_iter().map(|(look, way)| Picture { look, at: at(root, &way), ..Picture::default() }).collect()
}
/// Whether the listing of the files gave it: "file:", or "in:" for one inside of a sound file.
pub fn is_beside(at: &str) -> bool {
    at.starts_with("file:") || at.starts_with("in:")
}
/// "file:" and where it is.
pub fn at(root: &Path, way: &str) -> String {
    format!("file:{}", way.split('/').fold(root.to_path_buf(), |p, x| p.join(x)).to_string_lossy())
}

/// Subtitles and sounds of a film: beside it and in the folders "Subs".
pub fn words_and_sounds(tree: &Tree, dir: &str, stem: &str) -> Vec<Beside> {
    let Some(d) = tree.get(dir) else { return vec![] };
    let mut l = vec![];
    find(d, dir, stem, true, &mut l);
    let alone = d.files.iter().filter(|e| tree::is_video(&e.name)).nth(1).is_none();
    for s in d.subs.iter().filter(|s| ["subs", "subtitles", "sub"].contains(&s.to_lowercase().as_str())) {
        let way = join(dir, s);
        if let Some(x) = tree.get(&way) {
            find(x, &way, stem, false, &mut l);
            if l.is_empty() && alone {
                find(x, &way, "", false, &mut l);
            }
        }
        let own = join(&way, stem);
        if let Some(x) = tree.get(&own) {
            find(x, &own, "", false, &mut l);
        }
    }
    l
}

fn find(d: &Dir, dir: &str, stem: &str, sounds: bool, to: &mut Vec<Beside>) {
    for e in d.starting(stem) {
        let (s, ext) = split_name(&e.name);
        let Some(rest) = s.strip_prefix(stem) else { continue };
        let sound = sounds && is_sound(&e.name);
        let sub = SUBS.contains(&ext.as_str()) || ext == "sup" || ext == "idx";
        // "Film 2.srt" is not one of "Film.mkv".
        let fits = stem.is_empty() || rest.is_empty() || rest.starts_with(['.', '_', '-', ' ', '(', '[']) && !rest.trim_start_matches(['.', '_', '-', ' ']).starts_with(|c: char| c.is_ascii_digit());
        // Of the two files of DVD subtitles the one with the times counts.
        if !(sound || sub) || !fits || ext == "sub" && d.get(&format!("{s}.idx")).is_some() || sound && ["-theme", ".theme"].iter().any(|t| rest.ends_with(t)) {
            continue;
        }
        to.push(said(join(dir, &e.name), ext, rest, sound));
    }
}

/// "en.forced", "French", "pt-BR", "2_English", "en.Comments of the maker".
fn said(way: String, codec: String, rest: &str, sound: bool) -> Beside {
    let mut b = Beside { way, sound, codec, ..Beside::default() };
    let words: Vec<&str> = rest.split(['.', '_', ' ', '(', ')', '[', ']']).map(|w| w.trim_matches('-')).filter(|w| !w.is_empty()).collect();
    let mut title = vec![];
    for (i, w) in words.iter().enumerate() {
        let small = w.to_lowercase();
        match small.as_str() {
            "forced" | "foreign" => b.forced = true,
            "sdh" | "cc" => b.sounds = true,
            "hi" if words.len() > 1 && (i > 0 || !b.language.is_empty()) => b.sounds = true,
            "default" => b.default = true,
            _ => {
                let n = language_of_code(small.split('-').next().unwrap_or("")) as usize;
                let n = if n > 0 { n } else { LANGUAGES.iter().take(36).skip(1).position(|l| l.eq_ignore_ascii_case(w)).map_or(0, |i| i + 1) };
                if n > 0 && b.language.is_empty() && title.is_empty() {
                    b.language = LANGUAGE_CODES[n].to_lowercase();
                } else if !small.bytes().all(|c| c.is_ascii_digit()) {
                    title.push(*w);
                }
            }
        }
    }
    b.title = title.join(" ");
    b
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::Entry;
    use std::sync::Arc;

    fn tree(ways: &[&str]) -> Tree {
        let mut t = Tree::new();
        for w in ways {
            let (d, n) = tree::split(w);
            let x = Arc::make_mut(t.entry(d.into()).or_default());
            x.files.push(Entry { name: n.into(), size: 1, ..Entry::default() });
            x.files.sort_by(|a, b| a.name.cmp(&b.name));
            if !d.is_empty() {
                let (up, s) = tree::split(d);
                let u = Arc::make_mut(t.entry(up.into()).or_default());
                if !u.subs.contains(&s.to_string()) {
                    u.subs.push(s.into());
                }
            }
        }
        t
    }

    #[test]
    fn pictures_by_name() {
        let t = tree(&[
            "a/folder.jpg",
            "a/Poster.jpg",
            "a/fanart2.jpg",
            "a/fanart.jpg",
            "a/clearlogo.png",
            "a/other.jpg",
            "a/extrafanart/x.jpg",
            "a/season01-poster.jpg",
            "a/season-specials-poster.jpg",
            "a/season10.jpg",
            "a/disc.png",
            "a/landscape.jpg",
            "b/Film-poster.jpg",
            "b/Film-fanart.jpg",
            "b/Film 2-poster.jpg",
            "b/Film.jpg",
            "b/S01E01-thumb.jpg",
            "b/metadata/S01E01.jpg",
        ]);
        let of = |dir: &str, w: Whose| all(&t, Path::new("/f"), dir, &[w]).into_iter().map(|p| (p.look, p.at)).collect::<Vec<_>>();
        let f = |n: &str| format!("file:/f/{n}");
        assert_eq!(
            of("a", Whose::Folder),
            [
                (Look::Poster, f("a/Poster.jpg")),
                (Look::Poster, f("a/folder.jpg")),
                (Look::Backdrop, f("a/fanart.jpg")),
                (Look::Backdrop, f("a/fanart2.jpg")),
                (Look::Logo, f("a/clearlogo.png")),
                (Look::Thumb, f("a/landscape.jpg")),
                (Look::Disc, f("a/disc.png")),
                (Look::Backdrop, f("a/extrafanart/x.jpg"))
            ]
        );
        assert_eq!(of("b", Whose::Named("Film")), [(Look::Poster, f("b/Film-poster.jpg")), (Look::Poster, f("b/Film.jpg")), (Look::Backdrop, f("b/Film-fanart.jpg"))]);
        assert_eq!(of("b", Whose::Episode("S01E01")), [(Look::Poster, f("b/metadata/S01E01.jpg")), (Look::Poster, f("b/S01E01-thumb.jpg"))].into_iter().rev().collect::<Vec<_>>());
        assert_eq!(
            (of("a", Whose::Season(1)), of("a", Whose::Season(0)), of("a", Whose::Season(10))),
            (vec![(Look::Poster, f("a/season01-poster.jpg"))], vec![(Look::Poster, f("a/season-specials-poster.jpg"))], vec![(Look::Poster, f("a/season10.jpg"))])
        );
    }

    #[test]
    fn subtitles() {
        let t = tree(&[
            "Film.mkv",
            "Film.en.srt",
            "Film.fr.forced.srt",
            "Film 2.srt",
            "Film.hi.srt",
            "Film.en.hi.default.ass",
            "Film.de.Maker Notes.srt",
            "Film.fr.ac3",
            "Film.idx",
            "Film.sub",
            "Subs/Film.de.srt",
            "Subs/Film/2_English.srt",
        ]);
        let l: Vec<_> = words_and_sounds(&t, "", "Film").into_iter().map(|b| (b.codec, b.language, b.title, [b.forced, b.sounds, b.default, b.sound].map(u8::from))).collect();
        let is = |c: &str, l: &str, t: &str, f| (c.to_string(), l.to_string(), t.to_string(), f);
        assert_eq!(
            l,
            [
                is("srt", "de", "Maker Notes", [0; 4]),
                is("ass", "en", "", [0, 1, 1, 0]),
                is("srt", "en", "", [0; 4]),
                is("ac3", "fr", "", [0, 0, 0, 1]),
                is("srt", "fr", "", [1, 0, 0, 0]),
                is("srt", "hi", "", [0; 4]),
                is("idx", "", "", [0; 4]),
                is("srt", "de", "", [0; 4]),
                is("srt", "en", "", [0; 4])
            ]
        );
    }
}
