//! What a browser gets of Home's own library, against tests/fake_jellyfin.py with HOME=1 (ignored unless asked for: see library.sh).

use lectusplay_lists::api::library::PlayOut;
use lectusplay_lists::{Host, Json, Known, Lists, View, home_itself};
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Keeps what Home would fetch, and gives the browser only a name for it.
#[derive(Default)]
struct Page(Mutex<Vec<String>>);
impl Host for Page {
    fn picture(&self, url: &str) -> String {
        let mut l = self.0.lock().unwrap();
        l.push(url.into());
        format!("/web/p/{}", l.len())
    }
    fn play(&self, mut p: PlayOut, _: bool, _: u16) -> PlayOut {
        self.0.lock().unwrap().push(std::mem::take(&mut p.url));
        if let Some(m) = &mut p.more {
            m.headers.clear();
        }
        p
    }
}

fn ask(v: &View, page: &Page, what: &str, args: &str) -> Result<Json, String> {
    let a = v.answer(what, &Json::read(args).unwrap(), page, Arc::new(|_| ()))?;
    assert!(!a.contains("home-key") && !a.contains("127.0.0.1"), "{what} tells where Home is: {a}");
    Ok(Json::read(&a).unwrap())
}
fn list(j: &Json) -> &[Json] {
    if let Json::List(l) = j { l } else { panic!("{}", j.text()) }
}
fn text(j: &Json) -> &str {
    if let Json::Text(t) = j { t } else { panic!("{}", j.text()) }
}

#[test]
#[ignore]
fn a_browser_sees_posters_and_stories() {
    let at = std::env::var("FAKE_HOME").expect("run apps/home/lists/library.sh");
    home_itself(Some((format!("http://{at}"), "home-key".into())));
    let dir = std::env::temp_dir().join(format!("lists-library-{}", std::process::id()));
    let l = Lists::open(dir.clone(), "http://127.0.0.1:9");
    l.set(vec![Known { id: 7, sid: "aa".into(), record: r#"{"type":"folder","name":"Films"}"#.into(), by: String::new() }]);
    let (v, page) = (l.view("b", false, "0", "", false), Page::default());
    ask(&v, &page, "refresh", "[7]").unwrap();
    // The last of its steps is told on a thread of its own at times.
    std::thread::sleep(Duration::from_millis(200));

    let films = ask(&v, &page, "titles", "[1,\"\",2,0,50]").unwrap();
    // TitleOut: key, kind, name, year, genre, rating, picture, plot ...
    let names: Vec<&str> = list(&films).iter().map(|t| text(&list(t)[2])).collect();
    assert!(names.len() == 9 && names.contains(&"Metropolis"), "{names:?}");
    for t in list(&films) {
        assert!(text(&list(t)[6]).starts_with("/web/p/") && text(&list(t)[7]).len() > 10, "{}", t.text());
    }
    let key = list(&films).iter().map(|t| text(&list(t)[0]).to_string()).zip(&names).find(|x| *x.1 == "Metropolis").unwrap().0;
    // DetailsOut: plot, people, genre, wide ...
    let d = ask(&v, &page, "details", &format!("[\"{key}\"]")).unwrap();
    assert!(text(&list(&d)[0]).contains("planners") && text(&list(&d)[3]).starts_with("/web/p/"), "{}", d.text());
    // Home may fetch these from itself: they have its own key, which the page never sees.
    let asked = std::mem::take(&mut *page.0.lock().unwrap());
    assert!(asked.len() >= 10 && asked.iter().all(|u| u.starts_with(&format!("http://{at}/media/Items/")) && u.ends_with("ApiKey=home-key")), "{asked:?}");

    let shows = ask(&v, &page, "titles", "[2,\"\",2,0,50]").unwrap();
    let show = list(&shows).iter().find(|t| text(&list(t)[2]).contains("Log")).map(|t| text(&list(t)[0]).to_string()).unwrap();
    assert_eq!(list(&ask(&v, &page, "episodes", &format!("[\"{show}\"]")).unwrap()).len(), 9);
    assert!(text(&list(&ask(&v, &page, "details", &format!("[\"{show}\"]")).unwrap())[3]).starts_with("/web/p/"));

    // The pages in depth: one episode, somebody in a film, and what else is here of them.
    let e = ask(&v, &page, "episodes", &format!("[\"{show}\"]")).unwrap();
    let Some(Json::List(e)) = Json::read(&list(&e)[0].text()) else { panic!("{}", e.text()) };
    let one = ask(&v, &page, "inside", &format!("[\"{show}\",\"{}\"]", text(&e[0]))).unwrap();
    assert!(text(&list(&one)[0]).len() > 10, "{}", one.text());
    // Media servers keep names for the page of a title: here it is only answered, and `someone` asks them.
    list(&ask(&v, &page, "with_person", "[\"Brigitte Helm\",20]").unwrap());

    page.0.lock().unwrap().clear();
    ask(&v, &page, "play", &format!("[\"{key}\"]")).unwrap();
    let url = page.0.lock().unwrap().pop().unwrap();
    assert!(url.starts_with(&format!("http://{at}/media/")) && url.contains("home-key"), "{url}");

    // A film that is not there yet, and comes while the page is open: the lists are read once for each number, and not all the time.
    let films = || list(&ask(&v, &page, "titles", "[1,\"\",2,0,50]").unwrap()).len();
    let hide = |name: &str| {
        let mut s = std::net::TcpStream::connect(&at).unwrap();
        write!(s, "GET /test/hide?name={name} HTTP/1.0\r\n\r\n").unwrap();
        s.read_to_string(&mut String::new()).unwrap();
    };
    hide("Detour");
    assert_eq!((l.library(7), films()), (Some(true), 8));
    hide("");
    assert_eq!((l.library(7), l.library(8), films()), (Some(false), None, 8));
    std::thread::sleep(Duration::from_secs(5));
    assert_eq!((l.library(8), films()), (Some(true), 9));

    // Home looks at the limits itself: it hears who watches, for episodes and films alike, and after another person came.
    let tell = |path: &str| {
        let mut s = std::net::TcpStream::connect(&at).unwrap();
        write!(s, "GET /test/{path} HTTP/1.0\r\n\r\n").unwrap();
        s.read_to_string(&mut String::new()).unwrap();
    };
    let episode = list(&ask(&v, &page, "episodes", &format!("[\"{show}\"]")).unwrap())[1].text();
    let Some(Json::List(e)) = Json::read(&episode) else { panic!("{episode}") };
    tell("limit?who=1&name=Metropolis");
    tell("limit?who=1&name=A%20Light%20Offshore");
    let play = |of: &str| ask(&v, &page, of, &if of == "play" { format!("[\"{key}\"]") } else { format!("[\"{show}\",\"{}\"]", text(&e[0])) }).is_ok();
    let names = || ask(&v, &page, "episodes", &format!("[\"{show}\"]")).unwrap().text().matches("A Light Offshore").count();
    assert!(names() > 0 && play("play") && play("play_episode"));
    v.limit("1", "", true);
    assert!(names() == 0 && !play("play") && !play("play_episode") && ask(&v, &page, "details", &format!("[\"{key}\"]")).is_err());
    v.limit("0", "", false);
    assert!(names() > 0 && play("play") && play("play_episode"));

    // Without the folder of films for this person there are no films, but the shows are there.
    let limit = r#"{"groups":{"aa:1":{"mode":"not","ids":["films"]}}}"#;
    v.limit("1", limit, false);
    assert!(list(&ask(&v, &page, "titles", "[1,\"\",2,0,50]").unwrap()).is_empty());
    assert_eq!(list(&ask(&v, &page, "titles", "[2,\"\",2,0,50]").unwrap()).len(), 2);
    let _ = std::fs::remove_dir_all(dir);
}
