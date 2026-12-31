//! Tickets for other screens (docs/home.md, "Other screens"): a TV or a speaker fetches one title by itself, without a token, and with the ticket it can fetch nothing else.

use super::ask::{self, Q, field, word};
use super::convert::{self as pieces, held};
use super::parts::{self, Run};
use super::play::{sort_of, which};
use super::shelf::Index;
use super::source::{beside_from, end_of};
use super::who::{May, Me, known};
use super::{Ask, Home, No, Reply, Stock, find, item, pictures, profile, sound};
use crate::away::door::Way;
use crate::keep::{hex, now, random};
use crate::web::care::guests::MARK as GUEST;
use crate::web::screens::left::Does;
use crate::web::watch::{For, limit, stream, way};
use crate::web::{home_address, send, word as said};
use lectusplay_library::convert::{Can, Hls, How, Inside, Kind, Plan, SubDo, Want, What as Stream, decide, later, probe};
use lectusplay_library::know::{Look, Sort};
use lectusplay_library::{File, Item};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{self, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// It ends when it was not used for this long.
const OLD: Duration = Duration::from_secs(12 * 3600);
/// A channel that the device plays itself is asked for every few seconds, and nobody watches more than a few at once.
const OWN_OLD: Duration = Duration::from_secs(600);
const OWN: usize = 3;
/// So many songs and photos: what a player holds ready, and more than it can ask for at once. They live as long as those of screens, since nobody asks for a song that waits or rests.
const OWN_SONGS: usize = 100;
/// So many titles at once, so many tickets of one device, and so many subtitles of a film.
const AT_ONCE: usize = 50;
const EACH: usize = 200;
const WORDS: usize = 40;
/// A Chromecast is a page in a browser: without these it plays no pieces and shows no subtitles.
const CORS: &str =
    "Access-Control-Allow-Origin: *\r\nAccess-Control-Allow-Headers: Content-Type, Accept-Encoding, Range\r\nAccess-Control-Expose-Headers: Content-Length, Content-Range, Accept-Ranges\r\n";
/// The page that plays its own ticket comes from Home itself, so no other page gets to read it.
const QUIET: &str = "Referrer-Policy: no-referrer\r\n";
const FLAGS: &str = "DLNA.ORG_FLAGS=01700000000000000000000000000000";
const LIST: &str = "application/x-mpegurl";

/// Words for the same kind of file. Some screens refuse all but their own.
const SAME: [&[&str]; 10] = [
    &["video/x-matroska", "video/x-mkv", "video/mkv"],
    &["video/mp4", "video/x-m4v", "video/mpeg4"],
    &["video/mp2t", "video/vnd.dlna.mpeg-tts", "video/mpeg"],
    &["video/x-msvideo", "video/avi", "video/x-avi", "video/divx"],
    &["audio/mpeg", "audio/mp3", "audio/x-mp3"],
    &["audio/flac", "audio/x-flac"],
    &["audio/mp4", "audio/m4a", "audio/x-m4a"],
    &["audio/wav", "audio/x-wav", "audio/wave"],
    &["audio/ogg", "audio/x-ogg", "application/ogg"],
    &[LIST, "application/vnd.apple.mpegurl", "audio/x-mpegurl"],
];
fn mime(sort: &str, mimes: &[String]) -> String {
    let same = SAME.iter().find(|l| l.contains(&sort)).copied().unwrap_or(&[]);
    same.iter().find(|m| mimes.iter().any(|x| x == *m)).copied().unwrap_or(sort).into()
}

enum What {
    /// As it is.
    File,
    /// A song that is made into another file first.
    Made(Plan),
    Photo,
    /// In pieces, by a list of them.
    Pieces(Vec<(Plan, Want)>),
    /// The same pieces one behind the other.
    Whole(Vec<(Plan, Want)>),
    /// Of a service: the ticket that fetches it, what it is, and the limits when that was looked at.
    Service {
        ticket: String,
        sid: String,
        key: String,
        limit: Mutex<String>,
        /// A film that this screen does not play as it is.
        made: Option<Made>,
    },
}

/// How Home makes it: where it comes from, what is in it, and what becomes of it.
struct Made {
    from: std::path::PathBuf,
    inside: Inside,
    plans: Vec<(Plan, Want)>,
    whole: bool,
}

pub struct Ticket {
    device: String,
    who: String,
    /// In the library; "" for something of a service.
    item: String,
    file: String,
    what: What,
    mime: String,
    /// The item that has a picture, or the sealed address of one.
    picture: String,
    /// The number of each subtitle, and "vtt" or "srt".
    words: Vec<(u32, &'static str)>,
    /// The one that was chosen.
    first: Option<u32>,
    /// "http://192.168.1.10:8787/s/<ticket>"
    base: String,
    /// Where Home listens, which may be another number than the one in the address.
    port: u16,
    /// The device that asked plays it itself, also away from home.
    own: bool,
    used: Mutex<Instant>,
}

#[derive(Default)]
pub struct Tickets(Mutex<HashMap<String, Arc<Ticket>>>);
impl Tickets {
    fn put(&self, id: String, t: Ticket) {
        let mut l = held(&self.0);
        l.retain(|_, t| t.fresh());
        if l.values().filter(|x| x.device == t.device).count() >= EACH {
            let old = l.iter().filter(|x| x.1.device == t.device).min_by_key(|x| *held(&x.1.used)).map(|x| x.0.clone());
            old.and_then(|o| l.remove(&o));
        }
        l.insert(id, Arc::new(t));
    }
    fn get(&self, id: &str) -> Option<Arc<Ticket>> {
        held(&self.0).get(id).filter(|t| t.fresh()).cloned()
    }
}

impl Ticket {
    fn fresh(&self) -> bool {
        held(&self.used).elapsed() < lasts(self.own, self.live())
    }
    /// Of a service. Among those that a device plays itself these are its channels.
    fn live(&self) -> bool {
        matches!(self.what, What::Service { .. })
    }
    fn head(&self) -> &'static str {
        if self.own { QUIET } else { CORS }
    }
}
/// Of what a device plays itself, only a channel is watched.
fn does(live: bool) -> Does {
    if live { Does::Watches } else { Does::Listens }
}
fn lasts(own: bool, live: bool) -> Duration {
    if own && live { OWN_OLD } else { OLD }
}
/// Room for so many more that this device plays itself: the oldest go, and what runs for them. Songs never push out a channel.
fn room(home: &Home, device: &str, live: bool, more: usize) {
    let mut l: Vec<_> = held(&home.tickets.0).iter().filter(|x| x.1.own && x.1.device == device && x.1.live() == live).map(|x| (*held(&x.1.used), x.0.clone())).collect();
    l.sort();
    let over = (l.len() + more).saturating_sub(if live { OWN } else { OWN_SONGS });
    l.iter().take(over).for_each(|x| end(home, |k, _| *k == x.1));
}
/// Takes back all of which this is true, and ends what runs with them.
fn end(home: &Home, which: impl Fn(&str, &Ticket) -> bool) {
    let over: Vec<_> = held(&home.tickets.0).extract_if(|k, t| which(k, t)).collect();
    for (id, t) in over {
        match &t.what {
            What::Service { ticket, made, .. } => {
                if made.is_some() {
                    stop(home, &id);
                }
                stream::over(&home.watch, ticket);
            }
            What::Pieces(..) | What::Whole(..) => stop(home, &id),
            _ => {}
        }
    }
}

fn session_of(id: &str) -> String {
    format!("screen-{id}")
}
/// Nothing more is made for it.
fn stop(home: &Home, id: &str) {
    if let Some(v) = home.library.get().and_then(|s| s.convert().ok()) {
        v.all.stop(&session_of(id));
    }
}

/// What the screen plays.
struct Screen {
    profile: Value,
    mimes: Vec<String>,
    /// "vtt", "srt", or "" when it draws none.
    words: &'static str,
    stream: bool,
}

pub fn is_it(path: &str) -> bool {
    path.strip_prefix("/v1/tickets").is_some_and(|r| r.is_empty() || r.starts_with('/'))
}

/// `/v1/tickets`, for a device that joined.
pub fn answer(home: &Home, a: &Ask) -> Result<Reply, No> {
    let me = Me::of(home, a, &Q::of(&a.query)).filter(|m| !m.device.is_empty() && m.app.is_empty()).ok_or((401, "token"))?;
    let body = if a.body.is_empty() { Value::Null } else { serde_json::from_slice(&a.body).map_err(|_| (400, "bad"))? };
    let front = (a.at_home() || matches!(a.way, Way::Named(_))).then(|| a.under());
    let to = To::of(&a.method, &body, home_address(&a.host, a.to), a.to.port(), a.at_home(), front)?;
    answered(home, &me, "", (&a.method, &a.path), &body, &to).map(Reply::Json)
}
/// Where a ticket is for.
struct To {
    /// What stands in front of its path; nothing when Home knows no address of its own in the home.
    base: Option<String>,
    own: bool,
    port: u16,
}
impl To {
    /// What a screen gets is for the home. Away from it a device may only play something itself, and only by the address the admin allowed. `front`: what stands before a path for the one who asks, nothing when it came by no such way.
    fn of(method: &str, b: &Value, at: Option<SocketAddr>, port: u16, here: bool, front: Option<&str>) -> Result<To, No> {
        let own = method == "POST" && ask::yes(b, "own") == Some(true);
        if method == "POST" && !here && !(own && front.is_some()) {
            return Err((403, "away").into());
        }
        Ok(To { base: if own { front.map(String::from) } else { at.map(|at| format!("http://{at}")) }, own, port })
    }
}
/// For a browser, over its line; `front` as in [`To::of`].
#[allow(clippy::too_many_arguments)]
pub fn browser(home: &Home, me: &Me, watches: &str, method: &str, path: &str, b: &Value, at: (Option<SocketAddr>, u16), here: bool, front: Option<&str>) -> Result<Value, No> {
    answered(home, me, watches, (method, path), b, &To::of(method, b, at.0, at.1, here, front)?)
}
/// `watches`: who looks at it now, when the question names nobody.
#[allow(clippy::too_many_arguments)]
pub fn ask(home: &Home, me: &Me, watches: &str, method: &str, path: &str, b: &Value, at: Option<SocketAddr>, port: u16) -> Result<Value, No> {
    answered(home, me, watches, (method, path), b, &To { base: at.map(|at| format!("http://{at}")), own: false, port })
}
fn answered(home: &Home, me: &Me, watches: &str, (method, path): (&str, &str), b: &Value, to: &To) -> Result<Value, No> {
    match (method, path.strip_prefix("/v1/tickets").unwrap_or("x")) {
        ("POST", "") => {
            let q = Q::of("");
            let who = me.named(home, &if word(b, "who").is_empty() { q } else { q.with("userid", word(b, "who")) })?;
            let who = [who.as_str(), watches].into_iter().find(|w| !w.is_empty()).map_or_else(|| home.keep.admin(), String::from);
            make(home, me, &who, b, to)
        }
        ("DELETE", id) if id.len() > 1 => {
            home.tickets.get(&id[1..]).filter(|t| t.device == me.device).ok_or((404, "ticket"))?;
            end(home, |k, _| *k == id[1..]);
            Ok(json!({}))
        }
        _ => Err((404, "path").into()),
    }
}
/// One that is not needed any more.
pub fn over(home: &Home, id: &str) {
    end(home, |k, _| k == id);
}
/// A device that is no longer in the household.
pub fn gone(home: &Home, device: &str) {
    end(home, |_, t| t.device == device);
}
/// After a change of people, limits or services: whoever may not see something any more loses it in the middle.
pub fn look(home: &Home) {
    let all: Vec<_> = held(&home.tickets.0).iter().map(|x| (x.0.clone(), x.1.clone())).collect();
    let over: Vec<_> = all.into_iter().filter(|x| alive(home, &x.1).is_err()).map(|x| x.0).collect();
    end(home, |k, _| over.iter().any(|o| o == k));
}

fn make(home: &Home, me: &Me, who: &str, b: &Value, to: &To) -> Result<Value, No> {
    let front = to.base.as_ref().ok_or((503, "address"))?;
    let l = field(b, "items").as_array().filter(|l| !l.is_empty() && l.len() <= AT_ONCE).ok_or((400, "bad"))?;
    let mimes = field(b, "mimes").as_array().map_or(&[][..], |l| l).iter().take(300).filter_map(|m| m.as_str()).map(|m| m.to_lowercase()).collect();
    let live = word(&l[0], "item").is_empty();
    // One channel, or songs and photos (of_library looks at those). A film has addresses of its own for that, under /media.
    if to.own && (if live { l.len() > 1 || ask::int(&l[0], "kind") != Some(0) } else { l.iter().any(|i| word(i, "item").is_empty()) }) {
        return Err((400, "own").into());
    }
    // Neither a guest nor a program with a key.
    if to.own && (me.key || who.starts_with(GUEST)) {
        return Err((403, "own").into());
    }
    if to.own && super::time::over(home, &me.device, who, does(live)) {
        return Err((403, "time").into());
    }
    let words = match word(b, "words") {
        "" => "",
        "vtt" => "vtt",
        "srt" => "srt",
        _ => return Err((400, "words").into()),
    };
    let s = Screen { profile: field(b, "profile").clone(), mimes, words, stream: ask::yes(b, "stream") == Some(true) };
    let index = |k: &str| ask::int(b, k).and_then(|n| u32::try_from(n).ok());
    let mut made = vec![];
    for (n, i) in l.iter().enumerate() {
        let (id, chosen) = (hex(&random::<16>()), if n == 0 { (index("sound"), index("subtitle")) } else { (None, None) });
        let base = format!("{front}/s/{id}");
        let one = if word(i, "item").is_empty() { of_service(home, me, who, &s, i, &id, base, to)? } else { of_library(home, me, who, &s, i, chosen, base, to)? };
        made.push((id, one));
    }
    if to.own {
        room(home, &me.device, live, made.len());
    }
    // All of them or none.
    let l: Vec<Value> = made
        .into_iter()
        .map(|(id, (t, told))| {
            home.tickets.put(id, t);
            told
        })
        .collect();
    Ok(json!({"until": now() + lasts(to.own, live).as_millis() as i64, "items": l}))
}

#[allow(clippy::too_many_arguments)]
fn of_library(home: &Home, me: &Me, who: &str, s: &Screen, b: &Value, (heard, drawn): (Option<u32>, Option<u32>), base: String, to: &To) -> Result<(Ticket, Value), No> {
    let stock = home.library.get().ok_or((404, "path"))?;
    let (x, may, id) = (stock.now(), May::of(home, who), ask::id(word(b, "item")));
    let i = match find(&x, &may, &id) {
        Err(_) if x.shelf.find(&id).is_some() => return Err((403, "limit").into()),
        i => i?,
    };
    let sort = match item::media(&i) {
        "Audio" => "song",
        "Video" => "film",
        "Photo" => "photo",
        _ => return Err((404, "file").into()),
    };
    if to.own && sort == "film" {
        return Err((400, "own").into());
    }
    let f = &which(&i, &id, Some(word(b, "file")).filter(|f| !f.is_empty()))?;
    for p in parts::each(f) {
        x.shelf.path(&i, &p).filter(|p| p.is_file()).ok_or((404, "file"))?;
    }
    let end = end_of(&f.way);
    let (what, form, name, kind) = match sort {
        // Those that no screen knows, such as HEIC, become a JPEG, and none is larger than it can show.
        "photo" => (What::Photo, "file", "play.jpg".into(), if end == "png" { "image/png" } else { "image/jpeg" }),
        _ => {
            let want = Want { sound: heard, subtitle: drawn.and_then(|n| pieces::sub(&x, &i, f, n)), ..Want::default() };
            match how(stock, s, (&x, &i, f), drawn, want)? {
                What::File => (What::File, "file", format!("play.{end}"), sort_of(&end)),
                w @ What::Made(_) => (w, "file", "play.m4a".into(), "audio/mp4"),
                w @ What::Whole(..) => (w, "stream", "from/0/play.ts".into(), "video/mp2t"),
                What::Pieces(l) => {
                    let form = if l[0].0.kind == Kind::Ts { "ts" } else { "mp4" };
                    (What::Pieces(l), form, "list.m3u8".into(), LIST)
                }
                w => (w, "file", String::new(), ""),
            }
        }
    };
    // Those with letters only: pictures of letters are drawn by Home.
    let letters = |c: &str| matches!(c, "subrip" | "ass" | "ssa" | "webvtt" | "mov_text" | "text" | "srt" | "vtt");
    let inside = f.inside.streams.iter().filter(|t| t.what == Stream::Subtitle && letters(&t.codec)).map(|t| (t.index, t.title.as_str(), t.language.as_str()));
    let beside = f.beside.iter().zip(beside_from(f)..).filter(|(b, _)| !b.sound && letters(&end_of(&b.way))).map(|(b, n)| (n, b.title.as_str(), b.language.as_str()));
    let l: Vec<_> = inside.chain(beside).filter(|_| !s.words.is_empty() && sort == "film").take(WORDS).collect();
    let words = l.iter().map(|(n, name, language)| json!({"url": format!("{base}/{n}.{}", s.words), "form": s.words, "name": if name.is_empty() { language } else { name }, "language": language}));
    // An episode without a picture has that of its season or its show, a song that of its album.
    let above = [&i.parent, &i.show].into_iter().filter(|p| !p.is_empty()).filter_map(|p| x.shelf.find(p)).filter(|a| may.sees(&x, a)).map(|a| &**a);
    let picture = std::iter::once(&*i).chain(above).find(|a| a.facts.pictures.iter().any(|p| p.look == Look::Poster)).map_or(String::new(), |a| a.id.clone());
    let show = x.shelf.find(&i.show).filter(|_| i.sort == Sort::Episode);
    let mime = mime(kind, &s.mimes);
    let told = json!({
        "id": word(b, "item"), "url": format!("{base}/{name}"), "mime": mime, "form": form, "sort": sort,
        "title": show.map_or(i.name(), |s| s.name()), "line": line(&i),
        "picture": if picture.is_empty() { String::new() } else { format!("{base}/picture.jpg") },
        "ms": if sort == "photo" { 0 } else { f.ms() },
        "words": words.collect::<Vec<_>>(),
        "again": if form == "stream" { format!("{base}/from/{{ms}}/play.ts") } else { String::new() },
    });
    let first = drawn.filter(|n| l.iter().any(|w| w.0 == *n));
    let words = l.iter().map(|w| (w.0, s.words)).collect();
    Ok((
        Ticket {
            device: me.device.clone(),
            who: who.into(),
            item: i.id.clone(),
            file: f.id.clone(),
            what,
            mime,
            picture,
            words,
            first,
            base,
            port: to.port,
            own: to.own,
            used: Mutex::new(Instant::now()),
        },
        told,
    ))
}

/// "1927", "Season 1, episode 2", or who sings.
fn line(i: &Item) -> String {
    let f = &i.facts;
    match i.sort {
        Sort::Episode => match (f.season, f.number) {
            (Some(s), Some(n)) => format!("Season {s}, episode {n}"),
            _ => i.name().into(),
        },
        Sort::Song | Sort::AudioBook => i.more.as_ref().map_or(String::new(), |m| m.artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", ")),
        _ => f.year.map_or(String::new(), |y| y.to_string()),
    }
}

/// What the screen plays, and in what kind of pieces.
fn takes(s: &Screen, song: bool) -> Can {
    let mut can: Can = profile::can(&s.profile, song);
    let made = |kind, video: &[&str]| Hls { kind, video: video.iter().map(|v| v.to_string()).collect(), sound: vec!["aac".into()] };
    if song {
        can.hls = vec![made(Kind::Fmp4, &[])];
    } else if s.stream {
        // Only this kind can be put one behind the other.
        can.hls.retain(|h| h.kind == Kind::Ts);
    }
    if can.hls.is_empty() {
        can.hls.push(made(Kind::Ts, &["h264"]));
    }
    can
}
/// The same for a channel: one kind of pieces, with all that the screen plays when it takes the channel itself.
fn of_channel(s: &Screen) -> Can {
    let mut can = takes(s, false);
    let mut one = can.hls.iter().find(|h| h.kind == Kind::Ts).cloned().unwrap_or(Hls { kind: Kind::Ts, video: vec!["h264".into()], sound: vec!["aac".into()] });
    if s.stream && !can.files.is_empty() {
        let all = |of: fn(&lectusplay_library::convert::File) -> &Vec<String>| if can.files.iter().any(|f| of(f).is_empty()) { vec![] } else { can.files.iter().flat_map(of).cloned().collect() };
        (one.video, one.sound) = (all(|f| &f.video), all(|f| &f.sound));
    }
    (can.hls, can.files) = (vec![one], vec![]);
    can
}

/// How a film or a song comes to this screen.
fn how(stock: &Stock, s: &Screen, (x, i, f): (&Index, &Item, &File), drawn: Option<u32>, want: Want) -> Result<What, No> {
    let song = item::media(i) == "Audio";
    let can = takes(s, song);
    let v = stock.convert().ok().filter(|v| v.all.tools().is_some() && f.inside.ms > 0);
    let Some(v) = v else {
        if parts::several(f) {
            return Err((503, "ffmpeg").into());
        }
        let plan = decide(&f.inside, &can, &want, &Default::default());
        // Without ffmpeg a song is tried as it is: many screens take more than they say. So is a film of which nothing is known.
        return if song || plan.how == How::AsItIs || f.inside.streams.is_empty() { Ok(What::File) } else { Err((503, "ffmpeg").into()) };
    };
    let mut plans = parts::plans(x, i, f, &can, &want, drawn, &v.all.settings());
    // The screen gets them from the ticket.
    for (plan, _) in plans.iter_mut().filter(|p| !s.words.is_empty() && matches!(p.0.subtitles, SubDo::Beside(..))) {
        plan.subtitles = SubDo::None;
    }
    Ok(match plans[0].0.how {
        How::AsItIs => What::File,
        _ if song => What::Made(plans.swap_remove(0).0),
        _ if s.stream => What::Whole(plans),
        _ => What::Pieces(plans),
    })
}

#[allow(clippy::too_many_arguments)]
fn of_service(home: &Home, me: &Me, who: &str, s: &Screen, b: &Value, id: &str, base: String, to: &To) -> Result<(Ticket, Value), No> {
    let (own, port) = (to.own, to.port);
    let kind = ask::int(b, "kind").filter(|k| matches!(k, 0 | 1)).ok_or((400, "bad"))?;
    let (sid, live) = (word(b, "sid").to_string(), kind == 0);
    let key = format!("{kind}:{}", word(b, "id"));
    let host = For { watch: &home.watch, device: &me.device, who: who.into() };
    let t = home.watch.title(home, port, &sid, &key, &host)?;
    let more = if own { QUIET.into() } else { format!("{CORS}{}", dlna(false, live)) };
    // At a screen the path alone is enough; behind a proxy it begins with that of the address.
    let to = stream::Screen { head: more, mime: String::new(), base: if own { base.clone() } else { format!("/s/{id}") }, places: vec![], stream: s.stream, can: of_channel(s) };
    let of = stream::for_screen(&home.watch, &me.device, t.play, live, t.service, to, &|sort| mime(sort, &s.mimes));
    let of = of.map_err(|w| (if w == "ffmpeg" { 503 } else { 502 }, w))?;
    // What it is was looked at: a channel in lists goes to those that know them, and a film only to those that play it.
    let mut made = None;
    let (form, name) = match (live, of.list, s.stream) {
        (_, true, true) if !stream::cuts(&home.watch) => return Err((409, "form").into()),
        (_, true, true) => ("stream", "play.ts".into()),
        (_, true, false) => ("ts", "list.m3u8".to_string()),
        (true, false, true) => ("stream", "play.ts".into()),
        (true, false, false) if stream::cuts(&home.watch) => ("ts", "list.m3u8".into()),
        (true, false, false) => return Err((503, "ffmpeg").into()),
        (false, false, _) if of.inside.as_ref().is_some_and(|i| !fits(&s.profile, i)) => {
            made = match anew(home, s, &of.id, port) {
                Ok(m) => Some(m),
                Err(w) => {
                    stream::over(&home.watch, &of.id);
                    return Err(w);
                }
            };
            if s.stream { ("stream", "from/0/play.ts".into()) } else { (if made.as_ref().is_some_and(|m| m.plans[0].0.kind == Kind::Ts) { "ts" } else { "mp4" }, "list.m3u8".into()) }
        }
        (false, false, _) => ("file", format!("play.{}", of.end)),
    };
    let mime = if name == "list.m3u8" {
        mime(LIST, &s.mimes)
    } else if made.is_some() {
        mime("video/mp2t", &s.mimes)
    } else {
        of.mime
    };
    let picture = t.picture;
    let told = json!({
        "id": format!("{sid}:{key}"), "url": format!("{base}/{name}"), "mime": mime, "form": form, "sort": if live { "live" } else { "film" },
        "title": t.name, "line": if live { t.group } else if t.year > 0 { t.year.to_string() } else { String::new() },
        "picture": if picture.is_empty() { String::new() } else { format!("{base}/picture.jpg") },
        "ms": made.as_ref().map(|m| m.inside.ms).or(of.inside.map(|i| i.length)).unwrap_or(0), "words": [],
        "again": if made.as_ref().is_some_and(|m| m.whole) { format!("{base}/from/{{ms}}/play.ts") } else { String::new() },
    });
    let what = What::Service { ticket: of.id, sid, key, limit: Mutex::new(limit(&home.keep, who).0), made };
    Ok((
        Ticket {
            device: me.device.clone(),
            who: who.into(),
            item: String::new(),
            file: String::new(),
            what,
            mime,
            picture,
            words: vec![],
            first: None,
            base,
            port,
            own,
            used: Mutex::new(Instant::now()),
        },
        told,
    ))
}
/// A film of a service that is made anew. ffmpeg reads it from Home, which asks the service, one question at a time.
fn anew(home: &Home, s: &Screen, ticket: &str, port: u16) -> Result<Made, No> {
    let no = || No::Why(503, "ffmpeg");
    let v = home.library.get().ok_or_else(no)?.convert().map_err(|_| no())?;
    let tools = v.all.tools().ok_or_else(no)?;
    let from = way(&home.watch, ticket, port, false);
    let inside = probe(&tools, &from).ok().filter(|i| i.ms > 0).ok_or((502, "stream"))?;
    let mut can = takes(s, false);
    can.files.clear();
    let want = Want::default();
    let mut plan = decide(&inside, &can, &want, &v.all.settings());
    // Those in it are not known before it plays.
    plan.subtitles = SubDo::None;
    Ok(Made { from, inside, plans: vec![(plan, want)], whole: s.stream })
}
/// Whether a screen plays a film of a service as it is.
fn fits(profile: &Value, i: &stream::Inside) -> bool {
    let can = profile::can(profile, false);
    let has = |l: &[String], x: &str| l.is_empty() || x.is_empty() || l.iter().any(|y| y == x);
    let sound = i.sounds.first().map_or("", |s| profile::codec(&s.codec));
    can.files.iter().any(|f| has(&f.container, profile::container(i.kind)) && has(&f.video, profile::codec(&i.picture)) && has(&f.sound, sound))
}

// ---- what a screen fetches

fn dlna(photo: bool, stream: bool) -> String {
    let op = if stream { "DLNA.ORG_OP=00;DLNA.ORG_CI=1" } else { "DLNA.ORG_OP=01;DLNA.ORG_CI=0" };
    format!("transferMode.dlna.org: {}\r\ncontentFeatures.dlna.org: {op};{FLAGS}\r\n", if photo { "Interactive" } else { "Streaming" })
}

/// `/s/<ticket>/...`; nothing when it is about something else.
pub fn give(s: &mut TcpStream, home: &Home, a: &Ask) -> Option<io::Result<()>> {
    let rest = a.path.strip_prefix("/s/")?;
    let (id, rest) = rest.split_once('/').unwrap_or((rest, ""));
    let with = a.method != "HEAD";
    let found = home.tickets.get(id);
    let head = found.as_ref().map_or(CORS, |t| t.head());
    let no = |s: &mut TcpStream, code: u16, why: &str| Some(short(s, code, "application/json", &json!({"why": why}).to_string(), head, with));
    // Screens are at home. The way from outside leads to none but those of guests, and to what a device plays itself.
    if !a.at_home() && !found.as_ref().is_some_and(|t| t.who.starts_with(GUEST) || t.own && matches!(a.way, Way::Named(_))) {
        return no(s, 403, "path");
    }
    match a.method.as_str() {
        "OPTIONS" => return Some(short(s, 204, "text/plain", "", &format!("{head}Access-Control-Allow-Methods: GET, HEAD, OPTIONS\r\n"), true)),
        "GET" | "HEAD" => {}
        _ => return no(s, 405, "method"),
    }
    let Some(t) = found else { return no(s, 404, "ticket") };
    if alive(home, &t).is_err() {
        end(home, |k, _| k == id);
        return no(s, 404, "ticket");
    }
    *held(&t.used) = Instant::now();
    let r = match &t.what {
        What::Service { made: Some(m), .. } if rest != "picture.jpg" => of_made(s, home, a, id, &t, m, rest, with),
        What::Service { ticket, .. } => of_theirs(s, home, a, &t, ticket, rest, with),
        _ => of_ours(s, home, a, id, &t, rest, with),
    };
    Some(match r {
        Ok(r) => r,
        Err(No::Why(code, w)) => return no(s, code, w),
        Err(No::Said(code, w)) => return no(s, code, &w),
        Err(_) => return no(s, 503, "busy"),
    })
}

fn short(s: &mut TcpStream, code: u16, sort: &str, body: &str, more: &str, with: bool) -> io::Result<()> {
    let head = format!("HTTP/1.1 {code} {}\r\nContent-Type: {sort}\r\nContent-Length: {}\r\nCache-Control: no-store\r\n{more}Connection: close\r\n\r\n", said(code), body.len());
    s.write_all(if with { head + body } else { head }.as_bytes())
}

/// Whether the device, the person and the title are still what they were.
fn alive(home: &Home, t: &Ticket) -> Result<(), No> {
    if t.own && super::time::over(home, &t.device, &t.who, does(t.live())) {
        return Err((403, "time").into());
    }
    if !home.is_in(&t.device) || !known(home, &t.who) {
        return Err((404, "ticket").into());
    }
    let What::Service { sid, key, limit: had, .. } = &t.what else {
        let x = home.library.get().ok_or((404, "ticket"))?.now();
        let i = find(&x, &May::of(home, &t.who), &t.item)?;
        return if i.files.iter().any(|f| f.id == t.file) { Ok(()) } else { Err((404, "ticket").into()) };
    };
    if home.keep.value(&format!("service|{sid}")).is_none() {
        return Err((404, "ticket").into());
    }
    let now = limit(&home.keep, &t.who).0;
    if *held(had) != now {
        let host = For { watch: &home.watch, device: &t.device, who: t.who.clone() };
        home.watch.title(home, t.port, sid, key, &host)?;
        *held(had) = now;
    }
    Ok(())
}
/// Asked again and again while something runs: false as soon as the ticket is over.
fn goes(home: &Home, id: &str, t: &Ticket) -> bool {
    *held(&t.used) = Instant::now();
    !home.keep.all().over && held(&home.tickets.0).contains_key(id)
}

fn of_ours(s: &mut TcpStream, home: &Home, a: &Ask, id: &str, t: &Ticket, rest: &str, with: bool) -> Result<io::Result<()>, No> {
    let no = || No::Why(404, "path");
    let stock = home.library.get().ok_or_else(no)?;
    let (x, may) = (stock.now(), May::of(home, &t.who));
    let i = find(&x, &may, &t.item)?;
    let f = i.files.iter().find(|f| f.id == t.file).ok_or((404, "file"))?;
    let path = || x.shelf.path(&i, f).filter(|p| p.is_file()).ok_or(No::Why(404, "file"));
    let mut goes = || goes(home, id, t);
    // Only a screen asks for these words.
    let dlna = |photo, stream| if t.own { String::new() } else { dlna(photo, stream) };
    let mut file = |s: &mut TcpStream, p: &std::path::Path, sort: &str, more: &str| Ok(send(s, p, sort, &format!("Cache-Control: no-store\r\n{}{more}", t.head()), &a.range, with, &mut goes));
    if rest == "picture.jpg" {
        let p = pictures::shown(home, Some(&Me::holds(&t.device, &t.who)), &t.picture, &["images", "primary"], &Q::of("maxHeight=720"))?;
        return file(s, &p.path, p.kind, &dlna(true, false));
    }
    if let Some((n, end)) = rest.split_once('.').and_then(|(n, e)| Some((n.parse::<u32>().ok()?, e)))
        && t.words.contains(&(n, if end == "vtt" { "vtt" } else { "srt" }))
        && matches!(end, "vtt" | "srt")
    {
        let p = parts::words((stock, &x), &i, f, n, end)?;
        return file(s, &p, if end == "vtt" { "text/vtt; charset=utf-8" } else { "text/srt; charset=utf-8" }, "");
    }
    // Samsung asks where the subtitles are.
    let words = t.words.iter().find(|w| t.first.is_none_or(|n| n == w.0)).filter(|_| a.captions);
    let words = words.map_or(String::new(), |(n, end)| format!("CaptionInfo.sec: {}/{n}.{end}\r\n", t.base));
    match &t.what {
        What::File if rest.starts_with("play.") => file(s, &path()?, &t.mime, &(dlna(false, false) + &words)),
        What::Made(plan) if rest.starts_with("play.") => {
            let p = sound::made(stock.convert()?, f, &path()?, plan)?;
            file(s, &p, &t.mime, &dlna(false, false))
        }
        What::Photo if rest.starts_with("play.") => {
            let p = pictures::shown(home, Some(&Me::holds(&t.device, &t.who)), &t.item, &["images", "primary"], &Q::of("maxWidth=1920&maxHeight=1920"))?;
            file(s, &p.path, p.kind, &dlna(true, false))
        }
        What::Pieces(plans) => {
            let rest = if rest == "list.m3u8" { "master.m3u8" } else { rest };
            let run = Run::of(stock.convert()?, (&x, &i, f), plans, session_of(id))?;
            match run.answer(&rest.split('/').collect::<Vec<_>>(), "")? {
                Reply::File { path, sort, .. } => file(s, &path, &sort, ""),
                Reply::Text { sort: pieces::LIST, text } => Ok(short(s, 200, &t.mime, &text, t.head(), with)),
                Reply::Text { sort, text } => Ok(short(s, 200, sort, &text, t.head(), with)),
                _ => Err(no()),
            }
        }
        What::Whole(plans) => {
            let ms = place(rest)?;
            let mut run = Run::of(stock.convert()?, (&x, &i, f), plans, session_of(id))?;
            let (begins, at) = run.at(ms);
            let mut plans = plans.clone();
            plans.iter_mut().enumerate().for_each(|(n, p)| p.1.from = if n == begins { at } else { 0 });
            run.plans = &plans;
            let mut all = false;
            let r = whole(s, &t.mime, &words, (begins, at), with, &run, &mut goes, &mut all);
            if all {
                stop(home, id);
            }
            r
        }
        _ => Err(no()),
    }
}

/// One piece behind the other, through all parts of the film, until the end or until one of them leaves. `all` says that it came to the end.
#[allow(clippy::too_many_arguments)]
fn whole(s: &mut TcpStream, mime: &str, more: &str, (begins, at): (usize, u64), with: bool, run: &Run, goes: &mut dyn FnMut() -> bool, all: &mut bool) -> Result<io::Result<()>, No> {
    let head = format!("HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nCache-Control: no-store\r\n{CORS}{}{more}Connection: close\r\n\r\n", dlna(false, true));
    if !with {
        return Ok(s.write_all(head.as_bytes()));
    }
    // It is asked for again before each piece: whoever pauses for long finds that it was put away meanwhile.
    let read = |p: usize, n: u32| -> Result<Vec<u8>, No> {
        let get = || Ok::<_, No>(std::fs::read(run.session(p, true)?.piece(n).map_err(|w| No::Said(503, w))?));
        // It may be put away between the two.
        get()?.or_else(|_| get()?.map_err(|_| No::Why(503, "busy")))
    };
    let first = run.session(begins, true)?.from(at).start;
    let mut b = Some(read(begins, first)?);
    let mut send = || -> io::Result<()> {
        s.write_all(head.as_bytes())?;
        // A TV that is paused reads nothing for a long time.
        s.set_write_timeout(Some(Duration::from_secs(4 * 3600)))?;
        for p in begins..run.parts.len() {
            // Its list is only made when it comes.
            let Ok(film) = run.session(p, true) else { return Ok(()) };
            for n in film.from(if p == begins { at } else { 0 }) {
                let Some(mut b) = b.take().or_else(|| read(p, n).ok()) else { return Ok(()) };
                // For the screen it is one stream, whose time only goes on.
                if p > begins {
                    later(&mut b, run.parts[begins..p].iter().map(|f| f.1.ms as i64 * 90).sum());
                }
                for part in b.chunks(256 << 10) {
                    if !goes() {
                        return Ok(());
                    }
                    film.touch();
                    if let Err(e) = s.write_all(part) {
                        // The screen hung up: it jumps, or it is over.
                        film.left();
                        return Err(e);
                    }
                }
            }
        }
        *all = true;
        Ok(())
    };
    Ok(send())
}

/// A film of a service that Home makes anew.
#[allow(clippy::too_many_arguments)]
fn of_made(s: &mut TcpStream, home: &Home, a: &Ask, id: &str, t: &Ticket, m: &Made, rest: &str, with: bool) -> Result<io::Result<()>, No> {
    let v = home.library.get().ok_or((404, "path"))?.convert()?;
    let run = |plans| Run { v, parts: vec![(m.from.clone(), m.inside.clone())], plans, name: session_of(id) };
    let mut goes = || goes(home, id, t);
    if !m.whole {
        // Only one size: each would ask the service for the film once more.
        let rest = if rest == "list.m3u8" { "main.m3u8" } else { rest };
        return match run(&m.plans).answer(&[rest], "")? {
            Reply::File { path, sort, .. } => Ok(send(s, &path, &sort, &format!("Cache-Control: no-store\r\n{CORS}"), &a.range, with, &mut goes)),
            Reply::Text { text, .. } => Ok(short(s, 200, &t.mime, &text, t.head(), with)),
            _ => Err((404, "path").into()),
        };
    }
    let at = place(rest)?;
    let mut plans = m.plans.clone();
    plans[0].1.from = at;
    let mut all = false;
    let r = whole(s, &t.mime, "", (0, at), with, &run(&plans), &mut goes, &mut all);
    if all {
        stop(home, id);
    }
    r
}
/// 90000 of "from/90000/play.ts".
fn place(rest: &str) -> Result<u64, No> {
    rest.strip_prefix("from/").and_then(|r| r.strip_suffix("/play.ts")).and_then(|n| n.parse::<u64>().ok()).filter(|n| *n < 1 << 40).ok_or(No::Why(404, "path"))
}

/// Something of a service.
fn of_theirs(s: &mut TcpStream, home: &Home, a: &Ask, t: &Ticket, ticket: &str, rest: &str, with: bool) -> Result<io::Result<()>, No> {
    if rest == "picture.jpg" && !t.picture.is_empty() {
        return Ok(stream::picture_for(s, home, &t.picture, ticket, with));
    }
    if t.mime == LIST || SAME[9].contains(&t.mime.as_str()) {
        match stream::cut(&home.watch, ticket, rest, t.port) {
            Some(Ok(p)) if rest == "list.m3u8" => return Ok(short(s, 200, &t.mime, &std::fs::read_to_string(p).map_err(|_| (503, "stream"))?, t.head(), with)),
            Some(Ok(p)) => return Ok(send(s, &p, "video/mp2t", &format!("Cache-Control: no-store\r\n{}", t.head()), &a.range, with, &mut || true)),
            Some(Err(code)) => return Err((code, "stream").into()),
            None => {}
        }
    }
    // Only its beginning, and what that led to.
    let name = match rest.strip_prefix("u/") {
        Some(p) => format!("{ticket}/u/{}", p.split('.').next().unwrap_or("")),
        None if rest == "list.m3u8" || rest.starts_with("play.") => format!("{ticket}/play"),
        None => return Err((404, "path").into()),
    };
    Ok(stream::play_for(s, &home.watch, a, &name, with))
}
