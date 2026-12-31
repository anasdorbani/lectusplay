//! Playing: which files there are, and the files themselves as they are.

use super::ask::{self, field, safe, word};
use super::source::{beside_from, end_of, source};
use super::{Call, No, Reply, convert, item, parts, places, podcasts, profile};
use lectusplay_library::convert::{How, Inside, Want};
use lectusplay_library::{File, Item};
use serde_json::{Value, json};

/// The file that is meant: the source that was named, or the one whose number the item was asked with, or the best.
pub fn which(i: &Item, id: &str, wanted: Option<&str>) -> Result<File, No> {
    let by = |w: &str| i.files.iter().find(|f| w.len() >= 16 && f.id.starts_with(w)).cloned().or_else(|| parts::one(i, w));
    let named = match wanted.map(ask::id) {
        // Many apps name the item itself.
        Some(w) if w != i.id && !i.id.starts_with(&w) => Some(by(&w).ok_or((404, "file"))?),
        _ => None,
    };
    named.or_else(|| by(&ask::id(id))).or_else(|| i.files.first().cloned()).ok_or(No::Why(404, "file"))
}

pub fn info(c: &Call, id: &str, token: &str) -> Result<Reply, No> {
    let i = podcasts::ready(c, c.find(id)?);
    let body: Value = serde_json::from_slice(&c.a.body).unwrap_or(Value::Null);
    let wanted = Some(word(&body, "MediaSourceId")).filter(|w| !w.is_empty()).or(c.q.get("mediasourceid"));
    // Without a word about it, all of them, the one that was asked with first.
    let first = &which(&i, id, wanted)?;
    let mut l = vec![first];
    if wanted.is_none() {
        l.extend(i.files.iter().filter(|f| f.id != first.id));
    }
    let session = crate::keep::hex(&crate::keep::random::<16>());
    let mut l: Vec<Value> = l.into_iter().map(|f| ready(c, &i, f, &body, &session, token)).collect();
    // Subtitles are fetched by players that send no token.
    for s in l.iter_mut().filter_map(|s| s["MediaStreams"].as_array_mut()).flatten() {
        if let Some(u) = field(s, "DeliveryUrl").as_str().map(|u| format!("{u}?ApiKey={}", safe(token))) {
            s["DeliveryUrl"] = u.into();
        }
    }
    // LectusKey is what rooms call it.
    Ok(Reply::Json(json!({"MediaSources": l, "PlaySessionId": session, "LectusKey": places::key(c.home, &c.x, &i)})))
}

/// A source with how it plays on the device that asks. Without a word about the device it is as it is.
fn ready(c: &Call, i: &Item, f: &File, body: &Value, session: &str, token: &str) -> Value {
    let mut s = source(i, f);
    let several = parts::several(f) && f.inside.ms > 0 && f.rest.iter().all(|r| r.inside.ms > 0);
    let Ok(v) = c.stock.convert() else { return s };
    let whole = |k: &str| ask::int(body, k).or_else(|| c.q.int(&k.to_lowercase()));
    let not = |k: &str| ask::yes(body, k).or_else(|| c.q.yes(&k.to_lowercase())) == Some(false);
    let index = |k: &str| whole(k).and_then(|n| u32::try_from(n).ok());
    let song = item::media(i) == "Audio";
    let mut can = profile::can(field(body, "DeviceProfile"), song);
    if not("EnableDirectPlay") && not("EnableDirectStream") {
        can.files.clear();
    }
    let words = index("SubtitleStreamIndex");
    let want = Want {
        sound: index("AudioStreamIndex"),
        subtitle: words.and_then(|n| convert::sub(&c.x, i, f, n)),
        most: whole("MaxStreamingBitrate").and_then(|m| u64::try_from(m).ok()).filter(|m| *m > 0),
        from: whole("StartTimeTicks").map_or(0, |t| t.max(0) as u64 / 10_000),
        ..Want::default()
    };
    let known = f.inside.ms > 0 && v.all.tools().is_some();
    // What the admin allows away from home, when Home can make it smaller. Without that it goes as it is, which is better than not at all.
    let away = v.all.settings().most_away;
    let most = if known && away > 0 && c.a.from_far() && !not("EnableTranscoding") { Some(want.most.map_or(away, |m| m.min(away))) } else { want.most };
    let want = Want { most, ..want };
    // A film in several files is only one in pieces; without them the first file is played, and the app asks for the others.
    let one;
    let f = if parts::several(f) && !(several && known && !not("EnableTranscoding")) {
        one = parts::each(f).swap_remove(0);
        &one
    } else {
        f
    };
    // Nobody could look into it: then its ending says what it may be, and the app falls back when it does not play.
    let guess;
    let f = if f.inside.streams.is_empty() {
        guess = File { inside: Inside { container: profile::container(&end_of(&f.way)).into(), ..f.inside.clone() }, ..f.clone() };
        &guess
    } else {
        f
    };
    let plans = parts::plans(&c.x, i, f, &can, &want, words, &v.all.settings());
    let plan = plans[0].0.clone();
    let as_it_is = plan.how == How::AsItIs;
    s["SupportsDirectPlay"] = as_it_is.into();
    s["SupportsDirectStream"] = as_it_is.into();
    s["SupportsTranscoding"] = known.into();
    // In words, for LectusPlay's own apps: why it has to be changed, and why it cannot be.
    if !as_it_is {
        s["LectusWhy"] = plan.why.iter().map(|w| lectusplay_library::convert::plainly(w)).collect::<Vec<_>>().into();
        if v.all.tools().is_none() {
            s["LectusCannot"] = "Home needs ffmpeg for this, and it is not there. The admin can let Home get it.".into();
        } else if !known {
            s["LectusCannot"] = "Home cannot change it, as nobody can say how long it is.".into();
        }
    }
    if let Some((n, how, format)) = convert::how(&plan.subtitles, words) {
        s["DefaultSubtitleStreamIndex"] = n.into();
        if let Some(m) = s["MediaStreams"].as_array_mut().and_then(|l| l.iter_mut().find(|m| m["Index"] == n)) {
            m["DeliveryMethod"] = how.into();
            if how == "External" {
                let end = match format {
                    "webvtt" => "vtt",
                    "subrip" => "srt",
                    "hdmv_pgs_subtitle" => "sup",
                    f => f,
                };
                m["DeliveryUrl"] = format!("/Videos/{}/{}/Subtitles/{n}/0/Stream.{end}", i.id, f.id).into();
                m["IsExternalUrl"] = false.into();
            }
        }
    }
    if let Some(n) = want.sound {
        s["DefaultAudioStreamIndex"] = n.into();
    }
    if !as_it_is && known && !not("EnableTranscoding") {
        if song && profile::no_pieces(field(body, "DeviceProfile")) {
            s["TranscodingContainer"] = "mp4".into();
            s["TranscodingUrl"] = super::sound::address(i, f, &want, token).into();
            return s;
        }
        s["TranscodingSubProtocol"] = "hls".into();
        s["TranscodingContainer"] = if plan.kind == lectusplay_library::convert::Kind::Ts { "ts" } else { "mp4" }.into();
        // Apps read the reasons out of the address.
        let why = plan.why.join(",");
        let url = v.remember(&c.me.device, &i.id, &f.id, &format!("{session}{}", &f.id[..f.id.len().min(8)]), plans);
        s["TranscodingUrl"] = format!("{url}&TranscodeReasons={why}&ApiKey={}", safe(token)).into();
    }
    s
}

/// What a file is for a browser.
pub fn sort_of(end: &str) -> &'static str {
    match end {
        "mp3" => "audio/mpeg",
        "flac" => "audio/flac",
        "m4a" | "m4b" => "audio/mp4",
        "ogg" | "oga" | "opus" => "audio/ogg",
        "aac" => "audio/aac",
        "wav" => "audio/wav",
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "heic" | "heif" => "image/heic",
        "avif" => "image/avif",
        "epub" => "application/epub+zip",
        "pdf" => "application/pdf",
        "cbz" => "application/vnd.comicbook+zip",
        end => crate::films::sort_of(end),
    }
}

pub fn stream(c: &Call, id: &str) -> Result<Reply, No> {
    let i = c.find(id)?;
    let f = &which(&i, id, c.q.get("mediasourceid"))?;
    let path = c.x.shelf.path(&i, f).ok_or((404, "file"))?;
    Ok(Reply::File { path, sort: sort_of(&end_of(&f.way)).into(), more: "Cache-Control: no-store\r\n".into(), tag: None })
}

/// Subtitles: those that lie beside a file as they are, others made into what was asked for.
pub fn words(c: &Call, id: &str, source: &str, n: &str, end: &str) -> Result<Reply, No> {
    let i = c.find(id)?;
    let f = &which(&i, id, Some(source))?;
    let no = No::Why(404, "subtitles");
    let n = n.parse::<u32>().map_err(|_| (404, "subtitles"))?;
    let b = n.checked_sub(beside_from(f)).and_then(|n| f.beside.get(n as usize)).filter(|b| !b.sound && end_of(&b.way) == end);
    if parts::several(f) && matches!(end, "srt" | "vtt") && parts::drawn(f, n) {
        let path = parts::words((c.stock, &c.x), &i, f, n, end)?;
        return Ok(Reply::File { path, sort: sort_of(end).into(), more: "Cache-Control: no-store\r\n".into(), tag: None });
    }
    let Some(b) = b else {
        let path = convert::words(c.stock, &c.x, &i, f, n, end)?;
        return Ok(Reply::File { path, sort: sort_of(end).into(), more: "Cache-Control: no-store\r\n".into(), tag: None });
    };
    let path = c.x.shelf.beside(&i, f, b).ok_or(no)?;
    Ok(Reply::File { path, sort: sort_of(&end_of(&b.way)).into(), more: "Cache-Control: no-store\r\n".into(), tag: None })
}

/// Where the intro and the credits are.
pub fn parts(c: &Call, id: &str) -> Result<Reply, No> {
    let i = c.find(id)?;
    let f = &which(&i, id, None)?;
    let l = f.marks.iter().filter(|m| m.to > m.from).filter_map(|m| {
        let kind = item::part(m)?;
        let id = super::named("part", &format!("{} {kind} {}", f.id, m.from));
        Some(json!({"Id": id, "ItemId": i.id, "Type": kind, "StartTicks": m.from.min(1 << 40) * 10_000, "EndTicks": m.to.min(1 << 40) * 10_000}))
    });
    let only = c.q.small("includesegmenttypes");
    let l: Vec<Value> = l.filter(|p| only.is_empty() || only.iter().any(|o| p["Type"].as_str().is_some_and(|t| t.eq_ignore_ascii_case(o)))).collect();
    Ok(Reply::Json(json!({"TotalRecordCount": l.len(), "Items": l, "StartIndex": 0})))
}
