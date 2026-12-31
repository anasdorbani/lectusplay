//! Podcasts, with feeds that are made up and a server that stands in for theirs. An hour is 0.6 seconds here.

mod home;
use home::stand::{Stand, stand};
use home::*;
use serde_json::json;
use std::collections::HashMap;

type Pages = Arc<Mutex<HashMap<String, (u16, &'static str, Vec<u8>)>>>;

/// A server with pages that can be changed. One that has "ETag: x" says "nothing new" to who has that.
fn server() -> (Stand, Pages) {
    let pages: Pages = Arc::default();
    let p = pages.clone();
    let s = stand(Box::new(move |path| Some(p.lock().unwrap().get(path).cloned().unwrap_or((404, "", vec![])))));
    (s, pages)
}
fn put(p: &Pages, path: &str, what: impl Into<Vec<u8>>) {
    p.lock().unwrap().insert(path.into(), (200, "", what.into()));
}
/// An episode: its name, the day in March 2025, and what else it says.
fn item(at: &str, name: &str, day: u32, more: &str) -> String {
    format!(
        "<item><title>{name}</title><guid>{name}</guid><pubDate>{day:02} Mar 2025 06:00:00 GMT</pubDate><itunes:duration>10:00</itunes:duration>{more}<enclosure url=\"{at}/{name}.mp3\" length=\"100\" type=\"audio/mpeg\"/></item>"
    )
}
fn feed(title: &str, more: &str, items: &[String]) -> String {
    format!("<?xml version=\"1.0\"?><rss><channel><title>{title}</title><description>About {title}.</description>{more}{}</channel></rss>", items.concat())
}
/// A library with a folder for podcasts, and its number. `far` counts as outside; every other place on this computer is the own network.
fn begun_for(d: &Dir, far: &str) -> (Lib, String) {
    fs::create_dir_all(d.0.join("casts")).unwrap();
    let l = begun(d, far);
    let f = l.folders().into_iter().find(|f| f.kind == FolderKind::Podcasts).map(|f| f.id);
    let f = f.unwrap_or_else(|| l.add_folder("Podcasts", &d.0.join("casts").to_string_lossy(), FolderKind::Podcasts).unwrap().id);
    (l, f)
}
fn names(l: &Lib, id: &str) -> Vec<String> {
    l.shelf().within(id).map(|i| i.name().to_string()).collect()
}
fn episode(l: &Lib, name: &str) -> String {
    named(l, Sort::PodcastEpisode, name).id.clone()
}
fn files(d: &Dir) -> Vec<String> {
    let mut l: Vec<String> = fs::read_dir(d.0.join("casts")).unwrap().flatten().flat_map(|x| fs::read_dir(x.path()).unwrap().flatten()).map(|f| f.file_name().into_string().unwrap()).collect();
    l.sort();
    l
}
fn here(l: &Lib, id: &str) {
    until("an episode", || l.episode(id) == Fetch::Here);
    until("what is in it", || l.shelf().find(id).unwrap().files.first().is_some_and(|f| f.inside != Inside::default()));
}

#[test]
fn followed_fetched_and_kept() {
    let d = Dir::new();
    let (s, p) = server();
    let l3 = [item(&s.at, "One", 1, ""), item(&s.at, "Two", 2, "<itunes:explicit>yes</itunes:explicit>"), item(&s.at, "Three", 3, "")];
    put(&p, "/feed?key=secret", feed("Fog Hour", &format!("<itunes:author>Ada Example</itunes:author><itunes:image href=\"{}/cover.jpg\"/>", s.at), &l3));
    put(&p, "/cover.jpg", jpeg(300, 300));
    for n in ["One", "Two", "Three"] {
        put(&p, &format!("/{n}.mp3"), format!("sound of {n}"));
    }
    let (l, f) = begun_for(&d, &s.at);
    let url = format!("{}/feed?key=secret", s.at);
    let id = l.add_podcast(&f, &url, false).unwrap();
    assert!(l.add_podcast(&f, &url, false).unwrap_err().contains("already"));
    let cast = named(&l, Sort::Podcast, "Fog Hour");
    assert_eq!((cast.id.as_str(), cast.facts.about.as_deref(), cast.facts.studios.join(""), cast.facts.age.as_deref()), (id.as_str(), Some("About Fog Hour."), "Ada Example".into(), None));
    // The newest first, and none has a file yet.
    assert_eq!(names(&l, &id), ["Three", "Two", "One"]);
    let two = named(&l, Sort::PodcastEpisode, "Two");
    assert_eq!((two.files.len(), two.facts.age.as_deref(), two.facts.date.as_deref(), two.facts.minutes, two.parent.as_str()), (0, Some("18"), Some("2025-03-02"), Some(10), id.as_str()));
    assert_eq!(named(&l, Sort::PodcastEpisode, "One").facts.age, None);
    assert_eq!(size(&l.picture(&two.id, Look::Poster, 0, 0, 0).unwrap()), (300, 300));
    assert_eq!((l.counts().podcasts, l.folder_states().iter().find(|x| x.id == f).unwrap().count), (1, 1));
    // Nothing comes by itself, and nobody is told of what was there at first.
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!((s.count(".mp3"), l.episode(&two.id)), (0, Fetch::No));
    assert!(!l.told.lock().unwrap().iter().any(|e| matches!(e, Event::Added(_))));

    assert_ne!(l.fetch_episode(&two.id).unwrap(), Fetch::No);
    here(&l, &two.id);
    let i = l.shelf().find(&two.id).unwrap().clone();
    assert_eq!(fs::read(l.shelf().path(&i, &i.files[0]).unwrap()).unwrap(), b"sound of Two");
    assert_eq!((i.files[0].id.as_str(), i.chapters().len(), i.ms()), (i.id.as_str(), 3, 600_000));
    assert_eq!(files(&d), [format!("2025-03-02 Two [{}].mp3", &i.id[..8])]);
    assert_eq!((l.fetch_episode(&two.id).unwrap(), s.count("/Two.mp3")), (Fetch::Here, 1));

    l.keep_episode(&episode(&l, "One"), "1", true).unwrap();
    here(&l, &episode(&l, "One"));
    assert_eq!(l.keepers(&episode(&l, "One")).into_iter().collect::<Vec<_>>(), ["1"]);
    // The settings hold the key, and only their owner reads them.
    #[cfg(unix)]
    for f in ["settings.json".to_string(), format!("podcasts/{id}.json")] {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(fs::metadata(d.0.join("data/library").join(f)).unwrap().permissions().mode() & 0o777, 0o600);
    }
    drop(l);

    // After a start all is as it was, also when everything but the settings and what people said is lost.
    for lost in [false, true] {
        if lost {
            fs::remove_dir_all(d.0.join("data/library/podcasts")).unwrap();
            fs::remove_file(d.0.join("data/library/index")).unwrap();
        }
        let (l, _) = begun_for(&d, &s.at);
        until("the episodes", || names(&l, &id).len() == 3);
        here(&l, &two.id);
        here(&l, &episode(&l, "One"));
        assert_eq!((names(&l, &id), s.count("/Two.mp3"), l.keepers(&episode(&l, "One")).len()), (vec!["Three".to_string(), "Two".into(), "One".into()], 1, 1));
    }
    let (l, _) = begun_for(&d, &s.at);
    // Somebody deleted one by hand.
    fs::remove_file(d.0.join("casts/Fog Hour").join(format!("2025-03-02 Two [{}].mp3", &two.id[..8]))).unwrap();
    until("it is gone", || l.episode(&two.id) == Fetch::No && l.shelf().find(&two.id).unwrap().files.is_empty());
    l.forget_keeper("1").unwrap();
    assert!(l.keepers(&episode(&l, "One")).is_empty());
    l.remove_podcast(&id).unwrap();
    assert!(l.shelf().find(&id).is_none() && l.shelf().find(&two.id).is_none() && l.podcasts().is_empty() && !d.0.join("casts/Fog Hour").exists() && d.0.join("casts").exists());
}

#[test]
fn new_ones_are_looked_for_politely() {
    let d = Dir::new();
    let (s, p) = server();
    let one = feed("Lamps", "", &[item(&s.at, "One", 1, "")]);
    p.lock().unwrap().insert("/f".into(), (200, "ETag: \"a1\"\r\nLast-Modified: Sat, 01 Mar 2025 06:00:00 GMT\r\n", one.clone().into_bytes()));
    let (l, f) = begun_for(&d, &s.at);
    let id = l.add_podcast(&f, &format!("{}/f", s.at), false).unwrap();
    let asked = || s.count("/f");
    // The newest is a year old and more: once a day, which is 14 seconds here. Not before.
    let state = || l.podcasts().remove(0);
    let next = state().next - state().asked;
    assert!((12..=16).contains(&next), "{next}");
    std::thread::sleep(Duration::from_millis(800));
    assert_eq!(asked(), 1);
    drop(l);

    // One of today, so once an hour.
    let today = |n: i64| {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64 - 1000 + n;
        format!("<item><title>New {n}</title><guid>n{n}</guid><dc:date>{}</dc:date><enclosure url=\"{}/n{n}.mp3\"/></item>", utc(t), s.at)
    };
    let two = |l: &[String]| feed("Lamps", "", &[l.concat(), item(&s.at, "One", 1, "")]);
    let (n1, n2) = (today(1), today(2));
    p.lock().unwrap().insert("/f".into(), (200, "ETag: \"a2\"\r\n", two(std::slice::from_ref(&n1)).into_bytes()));
    let file = d.0.join(format!("data/library/podcasts/{id}.json"));
    let due = || {
        let mut v: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        v["next"] = 0.into();
        fs::write(&file, v.to_string()).unwrap();
    };
    due();
    let (l, _) = begun_for(&d, &s.at);
    until("a new one", || l.told.lock().unwrap().iter().any(|e| matches!(e, Event::Added(_))));
    assert_eq!(l.told.lock().unwrap().iter().filter_map(|e| if let Event::Added(a) = e { Some(a.clone()) } else { None }).collect::<Vec<_>>(), [vec![episode(&l, "New 1")]]);
    // It said what it had from the last time.
    let heads = s.log.lock().unwrap().iter().filter(|q| q.0 == "/f").map(|q| q.1.to_lowercase()).collect::<Vec<_>>();
    assert!(heads[1].contains("if-none-match: \"a1\"") && heads[1].contains("if-modified-since: sat, 01 mar 2025"), "{}", heads[1]);
    // "Nothing new", three times: each an hour after the last, and all stays.
    p.lock().unwrap().insert("/f".into(), (304, "", vec![]));
    let (n, t) = (asked(), Instant::now());
    until("three more", || asked() >= n + 3);
    assert!(t.elapsed() > Duration::from_millis(1100), "{:?}", t.elapsed());
    assert_eq!((names(&l, &id).len(), l.podcasts()[0].trouble.as_str()), (2, ""));
    // An empty one is a mistake, and a server that wants to be left alone is, for ten hours.
    put(&p, "/f", feed("Lamps", "", &[]));
    until("a mistake", || !l.podcasts()[0].trouble.is_empty());
    assert_eq!(names(&l, &id).len(), 2);
    p.lock().unwrap().insert("/f".into(), (429, "Retry-After: 36000\r\n", vec![]));
    until("too much", || l.podcasts()[0].trouble.contains("left alone"));
    let n = asked();
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(asked(), n);
    drop(l);
    // Then it is well again, and only what is new is told.
    due();
    put(&p, "/f", two(&[n2, n1]));
    let (l, _) = begun_for(&d, &s.at);
    until("another", || l.told.lock().unwrap().iter().any(|e| *e == Event::Added(l.shelf().items.iter().filter(|i| i.name() == "New 2").map(|i| i.id.clone()).collect())));
    assert_eq!((names(&l, &id), l.podcasts()[0].trouble.as_str()), (vec!["New 2".to_string(), "New 1".into(), "One".into()], ""));
    // Gone for good: not asked again.
    p.lock().unwrap().insert("/f".into(), (410, "", vec![]));
    until("gone", || l.podcasts()[0].over);
    let n = asked();
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!((asked(), names(&l, &id).len()), (n, 3));
}
/// "2025-03-01T06:00:00Z"
fn utc(t: i64) -> String {
    let (day, s) = (t.div_euclid(86_400) + 719_468, t.rem_euclid(86_400));
    let (era, doe) = (day.div_euclid(146_097), day.rem_euclid(146_097));
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{:04}-{m:02}-{:02}T{:02}:{:02}:{:02}Z", yoe + era * 400 + (m <= 2) as i64, doy - (153 * mp + 2) / 5 + 1, s / 3600, s / 60 % 60, s % 60)
}

#[test]
fn never_into_the_own_network() {
    let d = Dir::new();
    let ((s, p), (near, q)) = (server(), server());
    let (l, f) = begun_for(&d, &s.at);
    put(&q, "/feed", feed("At Home", "", &[item(&near.at, "Mine", 1, "")]));
    put(&q, "/Mine.mp3", "mine");
    put(&q, "/secret.mp3", "secret");
    put(&q, "/secret.jpg", jpeg(10, 10));
    // Not typed by an admin: not asked at all.
    let own = "leads into your own network";
    assert!(l.add_podcast(&f, &format!("{}/feed", near.at), false).unwrap_err().contains(own));
    // Neither by a redirect, a cover, an episode, a new address or a list.
    let to: &'static str = format!("Location: {}/feed\r\n", near.at).leak();
    p.lock().unwrap().insert("/away".into(), (302, to, vec![]));
    assert!(l.add_podcast(&f, &format!("{}/away", s.at), false).unwrap_err().contains(own));
    let to: &'static str = format!("Location: {}/secret.mp3\r\n", near.at).leak();
    p.lock().unwrap().insert("/Hop.mp3".into(), (302, to, vec![]));
    let more = format!("<itunes:image href=\"{0}/secret.jpg\"/><itunes:new-feed-url>{0}/feed</itunes:new-feed-url>", near.at);
    put(&p, "/bad", feed("Bad", &more, &[item(&near.at, "secret", 2, ""), item(&s.at, "Hop", 1, "")]));
    let bad = l.add_podcast(&f, &format!("{}/bad", s.at), false).unwrap();
    for e in ["secret", "Hop"] {
        let e = episode(&l, e);
        l.fetch_episode(&e).unwrap();
        until("a no", || matches!(l.episode(&e), Fetch::Failed(_)));
        assert!(matches!(l.episode(&e), Fetch::Failed(w) if w.contains(own)));
    }
    let opml =
        format!("<opml><body><outline text=\"Listed\" xmlUrl=\"{0}/feed\"/><outline text=\"Fine\" xmlUrl=\"{1}/fine\"/><outline text=\"Same\" xmlUrl=\"{1}/bad\"/></body></opml>", near.at, s.at);
    put(&p, "/fine", feed("Fine One", "", &[item(&s.at, "F", 1, "")]));
    assert_eq!(l.add_podcasts(&f, opml.as_bytes()), Ok(2));
    until("the list", || l.podcasts().iter().filter(|x| x.asked > 0).count() == 3);
    let mut all: Vec<(String, bool)> = l.podcasts().into_iter().map(|x| (x.name, x.trouble.contains(own))).collect();
    all.sort();
    assert_eq!(all, [("Bad".to_string(), false), ("Fine One".into(), false), ("Listed".into(), true)]);
    assert_eq!(near.len(), 0, "{:?}", near.log.lock().unwrap());
    // It is due again: the new address is not taken.
    drop(l);
    let file = d.0.join(format!("data/library/podcasts/{bad}.json"));
    let mut v: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    v["next"] = 0.into();
    fs::write(&file, v.to_string()).unwrap();
    let n = s.count("/bad");
    let (l, _) = begun_for(&d, &s.at);
    until("asked again", || s.count("/bad") > n);
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!((near.len(), l.podcasts().iter().any(|x| x.url == format!("{}/bad", s.at))), (0, true));

    // One that an admin typed is asked, and its episodes in the same place.
    l.add_podcast(&f, &format!("{}/feed", near.at), true).unwrap_err();
    let listed = l.podcasts().into_iter().find(|x| x.name == "Listed").unwrap().id;
    l.change_podcast(&listed, &format!("{}/feed", near.at), true).unwrap();
    let mine = episode(&l, "Mine");
    l.fetch_episode(&mine).unwrap();
    here(&l, &mine);
    for bad in ["", "ftp://x.example/f", "file:///etc/passwd", "/etc/passwd"] {
        assert!(l.add_podcast(&f, bad, true).is_err());
    }
}

#[test]
fn it_moves() {
    let d = Dir::new();
    let (s, p) = server();
    put(&p, "/old", feed("Harbour", "", &[item(&s.at, "One", 1, "")]));
    let (l, f) = begun_for(&d, &s.at);
    let id = l.add_podcast(&f, &format!("{}/old", s.at), false).unwrap();
    let one = episode(&l, "One");
    drop(l);
    // The new one calls its episodes something else, but they are the same files.
    put(&p, "/old", feed("Harbour", &format!("<itunes:new-feed-url>{}/new</itunes:new-feed-url>", s.at), &[]));
    put(&p, "/new", feed("Harbour Tales", "", &[item(&s.at, "Two", 2, ""), item(&s.at, "One", 1, "").replace("<guid>One", "<guid>https://x.example/1")]));
    let file = d.0.join(format!("data/library/podcasts/{id}.json"));
    let mut v: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    v["next"] = 0.into();
    fs::write(&file, v.to_string()).unwrap();
    let (l, _) = begun_for(&d, &s.at);
    until("the new place", || l.podcasts()[0].url.ends_with("/new") && names(&l, &id).len() == 2);
    assert_eq!((named(&l, Sort::Podcast, "Harbour Tales").id.as_str(), episode(&l, "One")), (id.as_str(), one));
    // Another one of the same name has a folder of its own.
    for n in ["Two", "Same"] {
        put(&p, &format!("/{n}.mp3"), n);
    }
    put(&p, "/same", feed("harbour", "", &[item(&s.at, "Same", 2, "")]));
    l.add_podcast(&f, &format!("{}/same", s.at), false).unwrap();
    for n in ["Two", "Same"] {
        let e = episode(&l, n);
        l.fetch_episode(&e).unwrap();
        here(&l, &e);
    }
    assert_eq!((fs::read_dir(d.0.join("casts")).unwrap().count(), files(&d).len()), (2, 2));
    // What did not work by itself is tried again when the feed is asked the next time.
    let today = item(&s.at, "Late", 3, "").replace("03 Mar 2025", "03 Mar 2099");
    put(&p, "/late", feed("Late Ones", "<sy:updatePeriod>hourly</sy:updatePeriod>", &[today]));
    l.set_settings(json!({"podcast_newest": 1})).unwrap();
    l.add_podcast(&f, &format!("{}/late", s.at), false).unwrap();
    let late = episode(&l, "Late");
    until("a no", || matches!(l.episode(&late), Fetch::Failed(_)));
    put(&p, "/Late.mp3", "late");
    here(&l, &late);
}

#[test]
fn only_so_many() {
    let d = Dir::new();
    let (s, p) = server();
    let all: Vec<String> = (1..=5).map(|n| item(&s.at, &format!("E{n}"), n, "")).collect();
    put(&p, "/f", feed("Many", "", &all));
    (1..=5).for_each(|n| put(&p, &format!("/E{n}.mp3"), format!("sound {n}")));
    let (l, f) = begun_for(&d, &s.at);
    assert!(l.set_settings(json!({"podcast_most": 0})).is_err() && l.set_settings(json!({"podcast_newest": 21})).is_err());
    l.set_settings(json!({"podcast_newest": 2, "podcast_most": 2})).unwrap();
    l.add_podcast(&f, &format!("{}/f", s.at), false).unwrap();
    let e: Vec<String> = (1..=5).map(|n| episode(&l, &format!("E{n}"))).collect();
    // The newest two by themselves.
    here(&l, &e[4]);
    here(&l, &e[3]);
    // Somebody keeps one of them and wants another: the one nobody played goes, and does not come back by itself.
    l.keep_episode(&e[4], "1", true).unwrap();
    l.fetch_episode(&e[0]).unwrap();
    here(&l, &e[0]);
    until("room", || l.episode(&e[3]) == Fetch::No);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!((files(&d).len(), s.count("/E4.mp3")), (2, 1));
    // One is kept and one was just played: there is no room, and nothing is lost.
    l.fetch_episode(&e[1]).unwrap();
    until("a no", || matches!(l.episode(&e[1]), Fetch::Failed(_)));
    assert!(matches!(l.episode(&e[1]), Fetch::Failed(w) if w.contains("no room")));
    assert_eq!((l.episode(&e[0]), l.episode(&e[4])), (Fetch::Here, Fetch::Here));
    // Six hours later there is.
    std::thread::sleep(Duration::from_millis(3700));
    l.fetch_episode(&e[1]).unwrap();
    here(&l, &e[1]);
    assert_eq!((l.episode(&e[0]), l.episode(&e[4]), files(&d).len()), (Fetch::No, Fetch::Here, 2));
    l.keep_episode(&e[1], "2", true).unwrap();
    assert!(l.keep_episode(&e[2], "1", true).unwrap_err().contains("no room"));
    // Both keep the same one: it stays as long as one of them does.
    l.keep_episode(&e[1], "1", true).unwrap();
    l.keep_episode(&e[1], "2", false).unwrap();
    assert_eq!(l.keepers(&e[1]).len(), 1);
}

#[test]
fn strange_servers() {
    let d = Dir::new();
    let (s, p) = server();
    let (l, f) = begun_for(&d, &s.at);
    let at = |x: &str| format!("{}{x}", s.at);
    put(&p, "/page", "<html><title>Sign in</title></html>");
    put(&p, "/cut", "<rss><channel><title>Cut</title><item><title>A</title><enclosure url='");
    p.lock().unwrap().insert("/loop".into(), (302, "Location: /loop\r\n", vec![]));
    p.lock().unwrap().insert("/no".into(), (403, "", vec![]));
    for bad in ["/none", "/page", "/loop", "/no"] {
        let e = l.add_podcast(&f, &at(bad), false).unwrap_err();
        assert!(!e.contains(&s.at) && e.len() > 10, "{e}");
    }
    assert!(l.podcasts().is_empty() && l.add_podcasts(&f, b"no list").is_err());
    l.add_podcast(&f, &at("/cut"), false).unwrap();
    assert!(l.add_podcast("films", &at("/cut"), false).is_err());
    // Names that want to go elsewhere, a page in the place of an episode, and an empty one.
    let odd = |n: &str, url: &str| format!("<item><title>{n}</title><guid>{url}</guid><enclosure url=\"{}{url}.mp3\"/></item>", s.at);
    put(&p, "/odd", feed("../../Odd/..", "", &[odd("../../../up", "/a"), odd("Page", "/b"), odd("Empty", "/c"), odd("Lost", "/d")]));
    put(&p, "/a.mp3", "a");
    p.lock().unwrap().insert("/b.mp3".into(), (200, "Content-Type: text/html\r\n", b"<html>".to_vec()));
    put(&p, "/c.mp3", "");
    l.add_podcast(&f, &at("/odd"), false).unwrap();
    for n in ["Page", "Empty", "Lost"] {
        let e = episode(&l, n);
        l.fetch_episode(&e).unwrap();
        until("a no", || matches!(l.episode(&e), Fetch::Failed(_)));
    }
    let up = l.shelf().items.iter().find(|i| i.name().contains("up")).unwrap().id.clone();
    l.fetch_episode(&up).unwrap();
    here(&l, &up);
    let i = l.shelf().find(&up).unwrap().clone();
    let path = fs::canonicalize(l.shelf().path(&i, &i.files[0]).unwrap()).unwrap();
    assert!(path.starts_with(fs::canonicalize(d.0.join("casts")).unwrap()) && files(&d).len() == 1, "{path:?} {:?}", files(&d));
    // The folder stays one for podcasts, and with it all of them go; no file is touched.
    assert!(l.change_folder(&f, None, None, Some(FolderKind::Films)).is_err() && l.change_folder("films", None, None, Some(FolderKind::Podcasts)).is_err());
    l.remove_folder(&f).unwrap();
    assert!(l.podcasts().is_empty() && l.shelf().items.is_empty() && path.is_file());
    // Asking outside is off.
    let (l, f) = (&l, l.add_folder("Again", &d.0.join("casts").to_string_lossy(), FolderKind::Podcasts).unwrap().id);
    l.set_settings(json!({"outside": false})).unwrap();
    let n = s.len();
    assert!(l.add_podcast(&f, &at("/odd"), true).is_err() && s.len() == n);
}

/// What it says its file is, and from where it was asked.
type Asked = Arc<Mutex<(String, Vec<String>)>>;
/// A server of its own for one file, which breaks off after some bytes and can go on. `mark` is its ETag.
fn breaks_off(all: &'static [u8], each: usize) -> (String, Asked) {
    use std::io::{Read, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let at = format!("http://{}", l.local_addr().unwrap());
    let state = Arc::new(Mutex::new(("\"m1\"".to_string(), vec![])));
    let s2 = state.clone();
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let mut s = s;
            let (mut b, mut x) = (vec![], [0; 1]);
            while !b.ends_with(b"\r\n\r\n") && s.read(&mut x).unwrap_or(0) > 0 {
                b.push(x[0]);
            }
            let q = String::from_utf8(b).unwrap().to_lowercase();
            let from = q.split("range: bytes=").nth(1).and_then(|r| r.split('-').next()?.parse::<usize>().ok()).unwrap_or(0);
            let mark = {
                let mut m = s2.lock().unwrap();
                m.1.push(format!("{from}"));
                m.0.clone()
            };
            let head = if from > 0 { format!("206 X\r\nContent-Range: bytes {from}-{}/{}", all.len() - 1, all.len()) } else { "200 X".into() };
            let _ = write!(s, "HTTP/1.1 {head}\r\nETag: {mark}\r\nContent-Length: {}\r\n\r\n", all.len() - from);
            let _ = s.write_all(&all[from..(from + each).min(all.len())]);
        }
    });
    (at, state)
}

#[test]
fn it_goes_on_where_it_broke_off() {
    let d = Dir::new();
    let (s, p) = server();
    let (l, f) = begun_for(&d, &s.at);
    let all: &'static [u8] = (0..100_000u32).map(|n| (n * 7 % 251) as u8).collect::<Vec<_>>().leak();
    let (at, state) = breaks_off(all, 40_000);
    put(&p, "/f", feed("Long", "", &[item(&s.at, "Long", 1, "")]));
    let to: &'static str = format!("Location: {at}/Long.mp3\r\n").leak();
    p.lock().unwrap().insert("/Long.mp3".into(), (302, to, vec![]));
    let id = l.add_podcast(&f, &format!("{}/f", s.at), false).unwrap();
    let e = episode(&l, "Long");
    // Not from there, as that is the own network; the test of going on needs one place for all.
    l.fetch_episode(&e).unwrap();
    until("a no", || matches!(l.episode(&e), Fetch::Failed(_)));
    assert!(state.lock().unwrap().1.is_empty());
    l.remove_podcast(&id).unwrap();
    drop(l);

    // The same with a library for which that server is outside.
    let feed_at = |at: &str| feed("Long", "", &[item(at, "Long", 1, "")]);
    let file = d.0.join("data/library/settings.json");
    let mut v: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    v["podcasts"] = json!([{"id": "0123456789abcdef0123456789abcdef", "folder": f, "url": format!("{}/g", s.at), "typed": true, "since": 1}]);
    fs::write(&file, v.to_string()).unwrap();
    put(&p, "/g", feed_at(&at));
    let (l, _) = begun_for(&d, &at);
    until("the feed", || l.shelf().items.iter().any(|i| i.name() == "Long" && i.sort == Sort::PodcastEpisode));
    let e = episode(&l, "Long");
    l.fetch_episode(&e).unwrap();
    here(&l, &e);
    let i = l.shelf().find(&e).unwrap().clone();
    let path = l.shelf().path(&i, &i.files[0]).unwrap();
    assert!(fs::read(&path).unwrap() == all);
    assert_eq!(state.lock().unwrap().1, ["0", "40000", "80000"]);

    // Half of it from before, and another file there now: all of it anew, and never a mix.
    fs::remove_file(&path).unwrap();
    until("it is gone", || l.episode(&e) == Fetch::No);
    drop(l);
    let half = path.with_file_name(format!(".{}.new", &e[..8]));
    let cast = d.0.join("data/library/podcasts/0123456789abcdef0123456789abcdef.json");
    let mut v: serde_json::Value = serde_json::from_slice(&fs::read(&cast).unwrap()).unwrap();
    v["halves"] = json!({e.as_str(): "\"old\""});
    fs::write(&cast, v.to_string()).unwrap();
    fs::create_dir_all(half.parent().unwrap()).unwrap();
    fs::write(&half, vec![1; 50_000]).unwrap();
    state.lock().unwrap().1.clear();
    let (l, _) = begun_for(&d, &at);
    std::thread::sleep(Duration::from_millis(200));
    assert!(half.is_file(), "kept over a start");
    l.fetch_episode(&e).unwrap();
    here(&l, &e);
    assert!(fs::read(&path).unwrap() == all && !half.exists());
    assert_eq!(state.lock().unwrap().1, ["50000", "0", "40000", "80000"]);
}

#[test]
fn moved_for_good() {
    let d = Dir::new();
    let (s, p) = server();
    let go = |from: &str, code: u16, to: &str| {
        let to: &'static str = format!("Location: {}{to}\r\n", s.at).leak();
        p.lock().unwrap().insert(from.into(), (code, to, vec![]));
    };
    let today = |n: &str| item(&s.at, n, 1, "").replace("01 Mar 2025", "01 Mar 2099");
    let good = feed("Tides", "<sy:updatePeriod>hourly</sy:updatePeriod>", &[today("One")]);
    // For good, then for now: only the first is remembered.
    go("/a", 301, "/b");
    go("/b", 302, "/c");
    put(&p, "/c", good.clone());
    let (l, f) = begun_for(&d, &s.at);
    l.add_podcasts(&f, format!("<opml><outline text=\"T\" xmlUrl=\"{}/a\"/></opml>", s.at).as_bytes()).unwrap();
    let url = || l.podcasts()[0].url.clone();
    until("the new address", || url().ends_with("/b"));
    let n = s.count("/a");
    // The new address stops working: after three times the old one is asked again, and that knows better now.
    p.lock().unwrap().insert("/b".into(), (404, "", vec![]));
    put(&p, "/a", good);
    until("the old address", || url().ends_with("/a"));
    until("it is well", || l.podcasts()[0].trouble.is_empty() && s.count("/a") > n);
    assert_eq!(names(&l, &l.podcasts()[0].id), ["One"]);
}
