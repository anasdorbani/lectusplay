//! What is known in the language of the home, and that language changed later.

mod home;
use home::*;
use serde_json::json;

const FILES: [&str; 3] = ["Metropolis (1927).mkv", "Nosferatu (1922).mkv", "Fog Signal (1931)/Season 1/Fog Signal S01E01.mkv"];

fn all(l: &Lib) {
    settled(l);
    until("all of it", || l.left() == 0);
    // And on the shelf.
    std::thread::sleep(Duration::from_millis(100));
}
fn about(l: &Lib, year: i32) -> String {
    l.shelf().items.iter().find(|i| i.facts.year == Some(year) && matches!(i.sort, Sort::Movie | Sort::Show)).and_then(|i| i.facts.about.clone()).unwrap_or_default()
}
fn genres(l: &Lib, year: i32) -> Vec<String> {
    l.shelf().items.iter().find(|i| i.facts.year == Some(year) && matches!(i.sort, Sort::Movie | Sort::Show)).map(|i| i.facts.genres.clone()).unwrap_or_default()
}

#[test]
fn the_language_of_the_home() {
    let (d, s) = (Dir::new(), stand::stand(Box::new(|_| None)));
    d.all(&FILES);
    let l = open(&d, &s.at);
    l.set_settings(json!({"language": "fr", "country": "FR"})).unwrap();
    l.begin();
    all(&l);
    assert!(about(&l, 1927).contains("Une ville a deux moitiés"), "{}", about(&l, 1927));
    assert!(genres(&l, 1927).iter().any(|g| g.eq_ignore_ascii_case("drame")), "{:?}", genres(&l, 1927));
    // There is only an English article about this one.
    assert!(about(&l, 1922).contains("A clerk travels"), "{}", about(&l, 1922));
    // TVmaze knows the show, but only in English; Wikipedia has it in French.
    assert!(about(&l, 1931).contains("Une gardienne attend"), "{}", about(&l, 1931));

    // Another language later: all of it comes anew, and nothing of the old one stays.
    let m = l.shelf().items.iter().find(|i| i.facts.year == Some(1922)).unwrap().id.clone();
    l.hand(&m, json!({"about": "What somebody wrote."})).unwrap();
    l.set_settings(json!({"language": "en", "country": "US"})).unwrap();
    all(&l);
    assert!(about(&l, 1927).contains("A city has two halves"), "{}", about(&l, 1927));
    assert!(!genres(&l, 1927).iter().any(|g| g.contains("drame")) && genres(&l, 1927).iter().any(|g| g.eq_ignore_ascii_case("drama")), "{:?}", genres(&l, 1927));
    assert!(!about(&l, 1931).contains("gardienne") && !about(&l, 1931).is_empty(), "{}", about(&l, 1931));
    assert_eq!(about(&l, 1922), "What somebody wrote.");
}

/// While nobody answers, what is there stays: another language does not empty the library.
#[test]
fn changed_without_a_line() {
    let shut = Arc::new(AtomicUsize::new(0));
    let x = shut.clone();
    let (d, s) = (Dir::new(), stand::stand(Box::new(move |_| (x.load(SeqCst) > 0).then(|| (503, "", vec![])))));
    d.all(&FILES);
    let l = begun(&d, &s.at);
    all(&l);
    shut.store(1, SeqCst);
    l.set_settings(json!({"language": "fr", "country": "FR"})).unwrap();
    std::thread::sleep(Duration::from_millis(300));
    assert!(about(&l, 1927).contains("A city has two halves"), "{}", about(&l, 1927));
}
