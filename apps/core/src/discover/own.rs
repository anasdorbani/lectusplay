//! The viewer's own lists at Trakt, MDBList, Simkl and TMDB as rows of what they have, what they have seen there, and what they thought of it.

use super::*;

/// What lets the app ask there as the viewer. Never show or log it.
#[derive(Clone, Default)]
pub struct OtherLogin {
    /// "trakt", "mdblist", "simkl" or "tmdb".
    pub from: String,
    /// The "client ID" of Trakt and Simkl.
    pub id: String,
    /// What came from signing in; for MDBList and TMDB the key.
    pub token: String,
}

/// A list that somebody keeps there.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OwnList {
    pub from: String,
    /// How that place finds it: "watchlist", a number, or "who/name".
    pub id: String,
    pub name: String,
    /// 0 when it is not said.
    pub count: i32,
}

/// Something seen there that the viewer has here.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SeenThere {
    pub key: String,
    /// When it was seen last, as that place writes it, or "".
    pub when: String,
    /// Season and number of each episode; none for a film.
    pub episodes: Vec<(i32, i32)>,
}

/// How often a row is asked for anew.
const FRESH: u64 = 3 * HOUR;
/// So many pages of a list at most.
const PAGES: i32 = 8;
const SIMKL: [(&str, &str); 5] = [("plantowatch", "Plan to watch"), ("watching", "Watching"), ("hold", "On hold"), ("completed", "Completed"), ("dropped", "Dropped")];

fn called(from: &str) -> &'static str {
    match from {
        "trakt" => "Trakt",
        "mdblist" => "MDBList",
        "simkl" => "Simkl",
        _ => "TMDB",
    }
}
fn why(from: &str, e: Fail) -> String {
    let n = called(from);
    match e {
        Fail::Refused(401 | 403) => format!("{n} did not accept this. Sign in again."),
        Fail::Refused(404) => format!("{n} does not have this list, or it is private."),
        Fail::Refused(420 | 426 | 429) => format!("{n} says it is too much for now. Try again later."),
        Fail::Refused(_) => format!("{n} answered with an error. Try again later."),
        _ => format!("{n} could not be reached. Check the internet connection."),
    }
}
/// A film or show inside of what a list says. Episodes and seasons count as their show.
fn one(x: &Json) -> Option<Card> {
    let (kind, o) = x.get("movie").map(|m| (Kind::Movie, m)).or_else(|| x.get("show").or_else(|| x.get("anime")).map(|s| (Kind::Series, s)))?;
    let c = Card { kind, name: o.text("title"), year: o.int("year", 0), id: o.get("ids").map_or(0, |i| i.int("tmdb", 0)), ..Default::default() };
    (!c.name.is_empty()).then_some(c)
}
fn mdb(x: &Json) -> Option<Card> {
    let kind = if x.text("mediatype") == "movie" { Kind::Movie } else { Kind::Series };
    let c = Card { kind, name: x.text("title"), year: x.int("release_year", 0), id: x.int("id", 0), ..Default::default() };
    (!c.name.is_empty()).then_some(c)
}
fn title(name: &str, y: i32, imdb: &str) -> Vec<(String, Json)> {
    let mut t = vec![("title".to_string(), text(name))];
    if y > 0 {
        t.push(("year".into(), whole_number(y)));
    }
    if !imdb.is_empty() {
        t.push(("ids".into(), object([("imdb", text(imdb))])));
    }
    t
}
fn whole_number(x: i32) -> Json {
    Json::Number(x.to_string())
}

impl Discover {
    /// One question to a place as the viewer. `path` begins with a slash.
    fn own(&self, l: &OtherLogin, method: &str, path: &str, body: &str) -> Got<String> {
        let more = if path.contains('?') { '&' } else { '?' };
        let bearer = format!("Bearer {}", l.token);
        let mut head: Vec<(&str, &str)> = vec![];
        let url = match l.from.as_str() {
            "trakt" => {
                head.extend(trakt_head(&l.id));
                format!("{}{path}", self.trakt())
            }
            "simkl" => {
                head.push(("Content-Type", "application/json"));
                format!("{}{path}{more}client_id={}&app-name=lectusplay&app-version=1.0", self.at("simkl", "https://api.simkl.com"), enc(&l.id))
            }
            _ => {
                head.push(("Content-Type", "application/json"));
                format!("{}{path}{more}apikey={}", self.at("mdblist", "https://api.mdblist.com"), enc(&l.token))
            }
        };
        if l.from != "mdblist" && !l.token.is_empty() {
            head.push(("Authorization", &bearer));
        }
        self.with(&url, method, &head, body)
    }
    fn own_json(&self, l: &OtherLogin, path: &str) -> Got<Json> {
        read(&self.own(l, "GET", path, "")?)
    }
    /// All pages of a list. Some places send everything at once, whatever page is asked for.
    fn pages(&self, l: &OtherLogin, path: &str) -> Got<Vec<Json>> {
        let more = if path.contains('?') { '&' } else { '?' };
        let mut all: Vec<Json> = vec![];
        for p in 1..=PAGES {
            let j = self.own_json(l, &format!("{path}{more}page={p}&limit=250"))?;
            let a = list(Some(&j));
            if a.is_empty() || p > 1 && a.first() == all.first() {
                break;
            }
            all.extend_from_slice(a);
            if a.len() != 250 {
                break;
            }
        }
        Ok(all)
    }

    /// The lists somebody has at one place.
    pub fn lists_at(&self, l: &OtherLogin) -> Result<Vec<OwnList>, String> {
        let made = |id: String, name: String, count: i32| OwnList { from: l.from.clone(), id, name, count };
        let mut all = vec![];
        let mut ask = || -> Got<()> {
            match l.from.as_str() {
                "trakt" => {
                    all.push(made("watchlist".into(), "Watchlist".into(), 0));
                    all.push(made("recommended".into(), "Recommended".into(), 0));
                    let j = self.own_json(l, "/users/me/lists?limit=100")?;
                    for x in list(Some(&j)) {
                        let slug = x.get("ids").map(|i| i.text("slug")).unwrap_or_default();
                        if !slug.is_empty() {
                            all.push(made(format!("me/{slug}"), x.text("name"), x.int("item_count", 0)));
                        }
                    }
                    for x in self.pages(l, "/users/likes/lists").unwrap_or_default() {
                        let Some(o) = x.get("list") else { continue };
                        let (slug, who) = (o.get("ids").map(|i| i.text("slug")), o.get("user").and_then(|u| u.get("ids")).map(|i| i.text("slug")));
                        if let (Some(slug), Some(who)) = (slug, who)
                            && !slug.is_empty()
                            && !who.is_empty()
                        {
                            all.push(made(format!("{who}/{slug}"), o.text("name"), o.int("item_count", 0)));
                        }
                    }
                }
                "mdblist" => {
                    all.push(made("watchlist".into(), "Watchlist".into(), 0));
                    let mut add = |j: &Json| {
                        for x in list(Some(j)) {
                            let id = x.int("id", 0);
                            if id > 0 && !all.iter().any(|a| a.id == id.to_string()) {
                                all.push(made(id.to_string(), x.text("name"), x.int("items", 0)));
                            }
                        }
                    };
                    add(&self.own_json(l, "/lists/user")?);
                    if let Ok(j) = self.own_json(l, "/lists/liked?limit=100") {
                        add(j.get("lists").unwrap_or(&j));
                    }
                }
                "simkl" => {
                    // Asked only to find out whether the sign-in still counts.
                    self.own(l, "GET", "/sync/activities", "")?;
                    all.extend(SIMKL.iter().map(|(id, n)| made(id.to_string(), n.to_string(), 0)));
                }
                _ => {}
            }
            Ok(())
        };
        ask().map_err(|e| why(&l.from, e))?;
        Ok(all)
    }

    /// The list behind an address of Trakt, MDBList or TMDB, whoever made it.
    pub fn list_of_link(&self, logins: &[OtherLogin], link: &str) -> Result<OwnList, String> {
        static WAYS: LazyLock<[(Regex, &str); 4]> = LazyLock::new(|| {
            [
                (words(r"(?i)mdblist\.com/lists/([\w.%-]+)/([\w.%-]+)"), "mdblist"),
                (words(r"(?i)trakt\.tv/users/([\w.%-]+)/lists/([\w.%-]+)"), "trakt"),
                (words(r"(?i)trakt\.tv/users/([\w.%-]+)/(watchlist)"), "trakt"),
                (words(r"(?i)themoviedb\.org/list/(\d+)()"), "tmdb"),
            ]
        });
        let (c, from) = WAYS.iter().find_map(|(r, from)| r.captures(link).map(|c| (c, *from))).ok_or("This is not the address of a list at Trakt, MDBList or TMDB.")?;
        let id = if from == "tmdb" { c[1].to_string() } else { format!("{}/{}", &c[1], &c[2]) };
        let mut l = OwnList { from: from.into(), id, ..Default::default() };
        let (name, cards) = self.cards_of(logins, from, &l.id)?;
        l.count = cards.len() as i32;
        l.name = if name.is_empty() { c[if from == "tmdb" { 1 } else { 2 }].split('-').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ") } else { name };
        if let Some(f) = l.name.get(..1) {
            l.name = format!("{}{}", f.to_uppercase(), &l.name[1..]);
        }
        Ok(l)
    }

    /// The name of a list, where the place says it, and what is in it.
    fn cards_of(&self, logins: &[OtherLogin], from: &str, id: &str) -> Result<(String, Vec<Card>), String> {
        let keys = self.keys();
        let mut l = logins.iter().find(|l| l.from == from).cloned().unwrap_or(OtherLogin { from: from.into(), ..Default::default() });
        if from == "trakt" && l.id.is_empty() {
            l.id = keys.trakt;
            if l.id.is_empty() {
                return Err("Lists of Trakt need your free client ID. Add it under Trakt first.".into());
            }
        }
        if from == "tmdb" && keys.tmdb.is_empty() {
            return Err("Lists of TMDB need your free key. Add it under TMDB first.".into());
        }
        let mut name = String::new();
        let ask = || -> Got<Vec<Card>> {
            Ok(match (from, id) {
                ("trakt", "recommended") => {
                    let mut all = vec![];
                    for (path, kind) in [("movies", "movie"), ("shows", "show")] {
                        let j = self.own_json(&l, &format!("/recommendations/{path}?limit=50"))?;
                        // These come without the word for what they are.
                        all.push(list(Some(&j)).iter().filter_map(|x| one(&object([(kind, x.clone())]))).collect());
                    }
                    mix(all)
                }
                ("trakt", "watchlist") => self.pages(&l, "/sync/watchlist")?.iter().filter_map(one).collect(),
                ("trakt", _) => {
                    let (who, slug) = id.split_once('/').unwrap_or(("me", id));
                    let at = if slug == "watchlist" { format!("/users/{who}/watchlist") } else { format!("/users/{who}/lists/{slug}") };
                    if slug != "watchlist" {
                        name = self.own_json(&l, &at)?.text("name");
                    }
                    self.pages(&l, &if slug == "watchlist" { at } else { format!("{at}/items") })?.iter().filter_map(one).collect()
                }
                ("mdblist", _) if l.token.is_empty() => {
                    let j = read(&self.with(&format!("{}/lists/{id}/json", self.at("mdbpage", "https://mdblist.com")), "GET", &[], "")?)?;
                    list(Some(&j)).iter().filter_map(mdb).collect()
                }
                ("mdblist", _) => {
                    let at = if id == "watchlist" { "/watchlist/items".to_string() } else { format!("/lists/{id}/items") };
                    let mut all: Vec<(i32, Card)> = vec![];
                    for p in 0..PAGES {
                        let j = self.own_json(&l, &format!("{at}?limit=250&offset={}", p * 250))?;
                        let both = [list(Some(&j)), list(j.get("movies")), list(j.get("shows"))];
                        let n: usize = both.iter().map(|a| a.len()).sum();
                        all.extend(both.into_iter().flatten().filter_map(|x| Some((x.int("rank", 0), mdb(x)?))));
                        if n < 250 {
                            break;
                        }
                    }
                    // Films and shows come apart; the rank puts them back together.
                    all.sort_by_key(|x| x.0);
                    all.into_iter().map(|x| x.1).collect()
                }
                ("simkl", _) => {
                    let mut all = vec![];
                    for kind in ["movies", "shows", "anime"] {
                        if kind == "movies" && matches!(id, "watching" | "hold") {
                            continue;
                        }
                        let j = self.own_json(&l, &format!("/sync/all-items/{kind}/{id}"))?;
                        all.push(list(j.get(kind)).iter().filter_map(one).collect());
                    }
                    mix(all)
                }
                _ => {
                    let mut all = vec![];
                    for p in 1..=PAGES {
                        let j = read(&self.tmdb_call(&format!("list/{id}"), &format!("language=en-US&page={p}"), &keys.tmdb)?)?;
                        name = j.text("name");
                        let a = list(j.get("items"));
                        all.extend(a.iter().filter(|x| x.text("media_type") != "person").map(|x| Self::tmdb_card(x, Kind::Movie)).filter(|c| !c.name.is_empty()));
                        if a.is_empty() || p >= j.int("total_pages", 1) {
                            break;
                        }
                    }
                    all
                }
            })
        };
        let mut ask = ask;
        let l = ask().map_err(|e| why(from, e))?;
        Ok((name, l))
    }

    /// One of these lists as a row of what the viewer has, in its own order. Without `fetch` only what came before.
    pub fn own_row(&self, c: &Catalog, logins: &[OtherLogin], who: &str, l: &OwnList, fetch: bool) -> Result<Shelf, String> {
        let key = format!("you/{who}/list/{}/{}", l.from, l.id);
        let said = match self.had(&key, if fetch { FRESH } else { EVER }) {
            Some(s) => s,
            None if !fetch => return Ok(Shelf::default()),
            None => match self.cards_of(logins, &l.from, &l.id) {
                Ok((_, cards)) => {
                    let s = write(&Json::List(cards.iter().map(|c| Json::List(vec![whole_number(c.kind as i32), text(&c.name), whole_number(c.year)])).collect()));
                    self.put(&key, &s);
                    s
                }
                Err(e) => self.had(&key, EVER).ok_or(e)?,
            },
        };
        let j = read(&said).unwrap_or(Json::Null);
        let card = |x: &Json| match list(Some(x)) {
            [Json::Number(k), Json::Text(n), Json::Number(y)] => {
                Some(Card { kind: if k == "1" { Kind::Movie } else { Kind::Series }, name: n.clone(), year: y.parse().unwrap_or(0), ..Default::default() })
            }
            _ => None,
        };
        let mut cards: Vec<Card> = list(Some(&j)).iter().filter_map(card).collect();
        c.find_cards(&mut cards);
        let titles = c.mine(&cards);
        Ok(Shelf { name: l.name.clone(), note: called(&l.from).into(), titles: keyed(c, &titles), ..Default::default() })
    }

    /// Everything seen at Trakt or Simkl that the viewer has here.
    pub fn seen_there(&self, c: &Catalog, l: &OtherLogin) -> Result<Vec<SeenThere>, String> {
        let ask = || -> Got<Vec<Json>> {
            Ok(match l.from.as_str() {
                "trakt" => {
                    let mut all = self.pages(l, "/sync/watched/movies")?;
                    all.extend(self.pages(l, "/sync/watched/shows")?);
                    all
                }
                "simkl" => {
                    let mut all = list(self.own_json(l, "/sync/all-items/movies/completed")?.get("movies")).to_vec();
                    for kind in ["shows", "anime"] {
                        all.extend_from_slice(list(self.own_json(l, &format!("/sync/all-items/{kind}?extended=full&include_all_episodes=yes"))?.get(kind)));
                    }
                    all
                }
                _ => vec![],
            })
        };
        let all = ask().map_err(|e| why(&l.from, e))?;
        let mut of: Vec<&Json> = vec![];
        let mut cards: Vec<Card> = vec![];
        for x in &all {
            if let Some(c) = one(x) {
                of.push(x);
                cards.push(c);
            }
        }
        c.find_cards(&mut cards);
        let mut had = HashSet::new();
        let mut out = vec![];
        for (x, card) in of.into_iter().zip(&cards) {
            let Some(t) = card.mine.filter(|t| had.insert(*t)).and_then(|t| c.get(t)) else { continue };
            let mut episodes = vec![];
            for s in list(x.get("seasons")) {
                let n = s.int("number", 0);
                episodes.extend(list(s.get("episodes")).iter().map(|e| (n, e.int("number", 0))).filter(|e| n > 0 && e.1 > 0));
            }
            if card.kind == Kind::Series && episodes.is_empty() {
                continue;
            }
            out.push(SeenThere { key: t.key, when: x.text("last_watched_at"), episodes });
        }
        Ok(out)
    }

    /// The number of a title at IMDb, or "".
    fn imdb(&self, kind: Kind, name: &str, y: i32) -> String {
        self.open_title(kind, name, y, "").map(|j| j.text("imdb")).ok().filter(|i| IMDB.is_match(i)).unwrap_or_default()
    }
    /// Tells a place what somebody thinks of a title, out of ten; 0 takes it back.
    pub fn rate(&self, l: &OtherLogin, kind: Kind, name: &str, y: i32, mark: i32) -> bool {
        let imdb = self.imdb(kind, name, y);
        if l.from == "mdblist" && imdb.is_empty() {
            return false;
        }
        let mut t = title(name, y, &imdb);
        if mark > 0 {
            t.push(("rating".into(), whole_number(mark.min(10))));
        }
        let body = write(&object([(if kind == Kind::Movie { "movies" } else { "shows" }, Json::List(vec![Json::Object(t)]))]));
        self.own(l, "POST", if mark > 0 { "/sync/ratings" } else { "/sync/ratings/remove" }, &body).is_ok()
    }

    /// Tells a place what plays. `what` is start, pause or stop; `episode` its season and number. Percent of the whole.
    pub fn watch(&self, l: &OtherLogin, what: &str, name: &str, y: i32, episode: Option<(i32, i32)>, percent: f32) -> bool {
        // MDBList knows titles only by their number.
        let imdb = if l.from == "mdblist" { self.imdb(if episode.is_none() { Kind::Movie } else { Kind::Series }, name, y) } else { String::new() };
        if l.from == "mdblist" && imdb.is_empty() {
            return false;
        }
        let t = title(name, y, &imdb);
        let mut b = match episode {
            None => vec![("movie".to_string(), Json::Object(t))],
            // MDBList has the episode inside of its show.
            Some((s, e)) if l.from == "mdblist" => {
                let mut t = t;
                t.push(("season".into(), object([("number", whole_number(s)), ("episode", object([("number", whole_number(e))]))])));
                vec![("show".into(), Json::Object(t))]
            }
            Some((s, e)) => vec![("show".into(), Json::Object(t)), ("episode".into(), object([("season", whole_number(s)), ("number", whole_number(e))]))],
        };
        b.push(("progress".into(), Json::Number(format!("{:.1}", percent.clamp(0.0, 100.0)))));
        match self.own(l, "POST", &format!("/scrobble/{what}"), &write(&Json::Object(b))) {
            // It knows this already.
            Err(Fail::Refused(409)) => true,
            r => r.is_ok(),
        }
    }

    // ---- signing in

    /// None when the key works, otherwise what to say.
    pub fn check_mdblist(&self, key: &str) -> Option<String> {
        match self.own(&OtherLogin { from: "mdblist".into(), token: key.into(), ..Default::default() }, "GET", "/user", "") {
            Ok(_) => None,
            Err(Fail::Refused(401 | 403)) => Some("MDBList does not know this key. Copy it again.".into()),
            Err(e) => Some(why("mdblist", e)),
        }
    }
    fn simkl_ask(&self, to: &str, form: &str) -> Got<(u16, Json)> {
        let url = format!("{}/oauth2/{to}", self.at("simkl", "https://api.simkl.com"));
        let (code, b) = self.polite(&url, 20, &Post { method: "POST", headers: &[("Content-Type", "application/x-www-form-urlencoded")], body: form })?;
        Ok((code, read(&b).unwrap_or(Json::Null)))
    }
    pub fn simkl_code(&self, id: &str) -> Result<TraktCode, String> {
        let no = "Simkl did not answer. Check the client ID.";
        let (_, j) = self.simkl_ask("device", &format!("client_id={}&scope=media%3Aread%20media%3Awrite", enc(id))).map_err(|_| no)?;
        let c = TraktCode { device: j.text("device_code"), code: j.text("user_code"), address: j.text("verification_uri"), every: j.int("interval", 5).max(1), lasts: j.int("expires_in", 900) };
        if c.device.is_empty() || c.code.is_empty() { Err(no.into()) } else { Ok(c) }
    }
    /// None while nobody has typed the code yet.
    pub fn simkl_try(&self, id: &str, device: &str) -> Result<Option<TraktPass>, String> {
        let form = format!("grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Adevice_code&client_id={}&device_code={}", enc(id), enc(device));
        match self.simkl_ask("token", &form) {
            Ok((200..300, j)) if !j.text("access_token").is_empty() => Ok(Some(simkl_pass(&j))),
            Ok((_, j)) if matches!(j.text("error").as_str(), "authorization_pending" | "slow_down") => Ok(None),
            Ok((429 | 500.., _)) | Err(_) => Ok(None),
            Ok(_) => Err("Simkl did not accept this. Try again.".into()),
        }
    }
    pub fn simkl_renew(&self, id: &str, refresh: &str) -> Result<TraktPass, String> {
        match self.simkl_ask("token", &format!("grant_type=refresh_token&client_id={}&refresh_token={}", enc(id), enc(refresh))) {
            Ok((200..300, j)) if !j.text("access_token").is_empty() => Ok(simkl_pass(&j)),
            _ => Err("Simkl did not accept this. Sign in again.".into()),
        }
    }
}

fn simkl_pass(j: &Json) -> TraktPass {
    TraktPass { token: j.text("access_token"), refresh: j.text("refresh_token"), lasts: j.int("expires_in", 604_800) }
}
