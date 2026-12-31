use crate::names::*;

fn above(path: &str) -> (Vec<String>, String) {
    let mut l: Vec<String> = path.split('/').map(Into::into).collect();
    let n = l.pop().unwrap();
    (l, lectusplay_core::folder::split_name(&n).0.to_string())
}

#[test]
fn films() {
    for (raw, title, year, edition, id) in [
        ("Metropolis (1927) [tmdbid-19]", "Metropolis", 1927, "", "tmdb 19"),
        ("Metropolis (1927) {tmdb-19} {edition-Director's Cut}", "Metropolis", 1927, "Director's Cut", "tmdb 19"),
        ("Metropolis (1927) [imdbid-tt0017136]", "Metropolis", 1927, "", "imdb tt0017136"),
        ("Metropolis {imdb-tt0017136} (1927) 1080p", "Metropolis", 1927, "", "imdb tt0017136"),
        ("Metropolis.1927.tt0017136.1080p", "Metropolis", 1927, "", "imdb tt0017136"),
        ("Metropolis [tmdbid=19]", "Metropolis", 0, "", "tmdb 19"),
        ("Metropolis (1927) Extended 1080p", "Metropolis", 1927, "Extended", ""),
        ("Nosferatu", "Nosferatu", 0, "", ""),
        ("Concert.2021.05.06.1080p", "Concert 2021-05-06", 2021, "", ""),
        ("Lamps 3D (2010)", "Lamps 3D", 2010, "", ""),
        ("Lamps (2010) 3D HSBS 1080p", "Lamps", 2010, "", ""),
        ("Lamps 3D.HSBS", "Lamps", 0, "", ""),
    ] {
        let f = film(raw);
        let ids = f.ids.iter().map(|(a, b)| format!("{a} {b}")).collect::<Vec<_>>().join(",");
        assert_eq!((f.title.as_str(), f.year, f.edition.as_str(), ids.as_str()), (title, year, edition, id), "{raw}");
    }
    assert_eq!(film("Lamps (2010) 3D HSBS 1080p").label(), "Full HD 3D");
    assert_eq!(film("Lamps (2010) 2160p HDR French").label(), "4K HDR French");
}

#[test]
fn versions_and_parts() {
    for (folder, stem, is) in [
        ("Lamps (2010)", "Lamps (2010) - 2160p", None),
        ("Lamps (2010)", "Lamps (2010) - [Extended]", Some("Extended")),
        ("Lamps (2010) [tmdbid-5]", "Lamps (2010) - Fan Restoration 1080p", Some("Fan Restoration")),
        ("Lamps (2010)", "Lamps (2010) [1080p]", None),
        ("Lamps (2010)", "Lamps (2010) - French", None),
        ("Lamps (2010)", "Lamps (2010)", None),
        ("Films", "Lamps (2010) - Extended", None),
    ] {
        assert_eq!(version(folder, stem).as_deref(), is, "{stem}");
    }
    assert_eq!(part("Lamps (2010) cd2"), Some(("Lamps (2010)".into(), 2, false)));
    assert_eq!(part("Lamps-disc1"), Some(("Lamps".into(), 1, false)));
    assert_eq!(part("Lamps.pt1"), Some(("Lamps".into(), 1, true)));
    assert_eq!(part("Lamps - Part B"), Some(("Lamps".into(), 2, true)));
    assert_eq!(part("Departed"), None);
    assert_eq!((part_folder("CD1"), part_folder("Disc 2"), part_folder("Discs")), (Some(1), Some(2), None));
}

#[test]
fn extras() {
    for (stem, size, is) in [
        ("Lamps (2010)-trailer", 1, Some(("Lamps (2010)", "trailer"))),
        ("Lamps.trailer", 1, Some(("Lamps", "trailer"))),
        ("Lamps-behindthescenes", 1, Some(("Lamps", "making"))),
        ("Lamps-deleted", 1, Some(("Lamps", "deleted"))),
        ("Lamps-sample", 1, Some(("Lamps", ""))),
        ("sample", 1, Some(("", ""))),
        ("Trailer 2", 1, Some(("", "trailer"))),
        ("The Last Interview", 2 << 30, None),
        ("Lamps (2010)", 1, None),
        ("Scene of the Lamps", 1, None),
    ] {
        assert_eq!(extra(stem, size), is.map(|(a, b): (&str, _)| (a.to_string(), b)), "{stem}");
    }
    assert_eq!((extras_folder("Behind The Scenes"), extras_folder("theme-music"), extras_folder("Season 1")), (Some("making"), Some("theme"), None));
}

#[test]
fn episodes() {
    // (path, only shows, show, year, season, number, last, title, folders of the show)
    for (path, shows, show, year, s, n, last, title, deep) in [
        ("Log (2019)/Season 01/Log S01E02 Fog.mkv", true, "Log", 2019, 1, 2, 0, "Fog", 2),
        ("Log (2019) [tvdbid-5]/Season 01/Log S01E01-E02.mkv", true, "Log", 2019, 1, 1, 2, "", 2),
        ("Log/S01E03E04E05.mkv", false, "Log", 0, 1, 3, 5, "", 1),
        ("Log/Log S01E03-04.mkv", false, "Log", 0, 1, 3, 4, "", 1),
        ("Log/Log 1x02 Storm.mkv", false, "Log", 0, 1, 2, 0, "Storm", 1),
        ("Log/Log.S01E03-1080p.mkv", false, "Log", 0, 1, 3, 0, "", 1),
        ("Log/Staffel 2/Folge 3 - Nebel.mkv", false, "Log", 0, 2, 3, 0, "Nebel", 2),
        ("Log/Specials/S00E01 Making.mkv", false, "Log", 0, 0, 1, 0, "Making", 2),
        ("Log S02/Log S02E09.mkv", false, "Log", 0, 2, 9, 0, "", 1),
        ("Log (2019)/Log S02/log.s02e09.mkv", false, "Log", 2019, 2, 9, 0, "", 2),
        ("Harbour News/Harbour News 2021-05-06 Tide.mkv", true, "Harbour News", 0, 2021, 506, 0, "Tide", 1),
        ("Harbour News/Season 2021/Harbour.News.2021.05.06.mkv", true, "Harbour News", 0, 2021, 506, 0, "", 2),
        ("[GRP] Night Boat - 012 [1080p].mkv", false, "Night Boat", 0, 1, 12, 0, "", 0),
        ("Night Boat/[GRP] Night Boat - 12v2 (1080p) [ABCD1234].mkv", true, "Night Boat", 0, 1, 12, 0, "", 1),
        ("Night Boat/Night Boat - 3 - The Pier.mkv", true, "Night Boat", 0, 1, 3, 0, "The Pier", 1),
        ("Night Boat/2/05.mkv", true, "Night Boat", 0, 2, 5, 0, "", 2),
        ("Log (2019)/tkl.s01e04.mkv", true, "Log", 2019, 1, 4, 0, "", 1),
        ("Downloads/Log.S01E04.mkv", false, "Log", 0, 1, 4, 0, "", 0),
    ] {
        let (a, stem) = above(path);
        let e = episode(&a, &stem, shows).unwrap_or_else(|| panic!("{path}"));
        assert_eq!((e.show.as_str(), e.year, e.season, e.number, e.last, e.title.as_str(), e.deep), (show, year, s, n, last, title, deep), "{path}");
    }
    for (path, shows) in [("Metropolis (1927)/Metropolis (1927).mkv", false), ("Apollo 13.mkv", false), ("1917.mkv", true), ("Lamps 2 (2010).mkv", false), ("Concert 2021-05-06.mkv", false)] {
        let (a, stem) = above(path);
        assert_eq!(episode(&a, &stem, shows), None, "{path}");
    }
    let (a, stem) = above("Log (2019) [tvdbid-5]/Season 01/Log S01E01.mkv");
    let e = episode(&a, &stem, true).unwrap();
    assert_eq!(e.ids, [("tvdb".to_string(), "5".to_string())]);
    let (a, stem) = above("News/News 2021-05-06.mkv");
    assert_eq!(episode(&a, &stem, true).unwrap().date, "2021-05-06");
}

#[test]
fn in_order() {
    let mut l = ["The Tide", "Lamps 10", "Lamps 2", "Élan", "A", "L'Été", "Der Turm", "Zoo"];
    l.sort_by_key(|n| order(n));
    assert_eq!(l, ["A", "Élan", "L'Été", "Lamps 2", "Lamps 10", "The Tide", "Der Turm", "Zoo"]);
    assert_eq!(camera_day("VID_20190824_101500").as_deref(), Some("2019-08-24"));
    assert_eq!(camera_day("Beach 2019"), None);
}
