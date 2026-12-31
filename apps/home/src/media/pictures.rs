//! `/Items/{id}/Images/...`: pictures of items and of people. A tag that Home gave out is enough to see one, as players and pages fetch them without a token; it cannot be guessed.

use super::ask::{self, Q};
use super::item::{LOOKS, tag};
use super::who::{May, Me};
use super::{Home, No, Reply, later};
use lectusplay_library::Shown;
use lectusplay_library::know::Look;

/// Pictures are made in these sizes only, so that nobody can fill the disk with all others.
const SIZES: [u32; 11] = [100, 200, 300, 400, 600, 800, 1080, 1280, 1920, 2560, 3840];
fn size(n: Option<i64>) -> u32 {
    let Some(n) = n.filter(|n| *n > 0) else { return 0 };
    SIZES.into_iter().find(|s| *s as i64 >= n).unwrap_or(0)
}

/// `rest` is what stands behind the number: "Images/Backdrop/0".
pub fn picture(home: &Home, me: Option<&Me>, id: &str, rest: &[&str], q: &Q) -> Result<Reply, No> {
    let shown = shown(home, me, id, rest, q)?;
    Ok(Reply::File { path: shown.path, sort: shown.kind.into(), more: "Cache-Control: private, max-age=86400\r\n".into(), tag: Some(shown.tag) })
}

pub fn shown(home: &Home, me: Option<&Me>, id: &str, rest: &[&str], q: &Q) -> Result<Shown, No> {
    let none = || No::from((404, "picture"));
    let stock = home.library.get().ok_or_else(none)?;
    let [_, look, rest @ ..] = rest else { return Err(none()) };
    let n: usize = rest.first().copied().or(q.get("imageindex")).unwrap_or("0").parse().map_err(|_| none())?;
    let given = q.get("tag").unwrap_or("");
    if look.eq_ignore_ascii_case("chapter") {
        let x = stock.now();
        let i = x.shelf.find(&ask::id(id)).ok_or_else(none)?;
        return later::chapter(home, i, n, given, || {
            let may = May::of(home, &me.ok_or((401, "token"))?.named(home, q)?);
            if may.sees(&x, i) { Ok(may.cut(&x, i).into_owned()) } else { Err(none()) }
        });
    }
    let look = LOOKS.iter().find(|l| l.1.eq_ignore_ascii_case(look)).ok_or_else(none)?.0;
    let most = |k: [&str; 3]| size(k.iter().find_map(|k| q.int(k)));
    let (wide, high) = (most(["maxwidth", "fillwidth", "width"]), most(["maxheight", "fillheight", "height"]));
    let (x, id) = (stock.now(), ask::id(id));
    let Some(i) = x.shelf.find(&id) else {
        let p = x.people().get(&id).filter(|p| look == Look::Poster && n == 0 && !p.picture.is_empty()).ok_or_else(none)?;
        if given != tag(home, &id, look, 0, &p.picture) {
            // Somebody is only there for who may see something with them.
            let me = me.ok_or((401, "token"))?;
            let may = May::of(home, &me.named(home, q)?);
            if !may.picture(&x, false, &p.picture) || !p.items.iter().any(|n| may.sees(&x, x.at(*n))) {
                return Err(none());
            }
        }
        return stock.person_picture(&p.name, wide.max(high)).ok_or_else(none);
    };
    // A song without a picture has that of its album.
    let i = match super::music::above(&x, i) {
        Some(a) if !i.facts.pictures.iter().any(|p| p.look == look) => x.shelf.find(&a.id).unwrap_or(i),
        _ => i,
    };
    // For whoever may not see all folders others are the first: the tag says which one was meant.
    let all: Vec<&str> = i.facts.pictures.iter().filter(|p| p.look == look).map(|p| p.at.as_str()).collect();
    let at = match all.iter().position(|at| given == tag(home, &i.id, look, n, at)) {
        Some(m) => m,
        None => {
            let me = me.ok_or((401, "token"))?;
            let may = May::of(home, &me.named(home, q)?);
            if !may.sees(&x, i) {
                return Err(none());
            }
            let i = may.cut(&x, i);
            let p = i.facts.pictures.iter().filter(|p| p.look == look).nth(n).ok_or_else(none)?;
            all.iter().position(|at| *at == p.at).ok_or_else(none)?
        }
    };
    stock.picture(&i.id, look, at, wide, high).ok_or_else(none)
}
