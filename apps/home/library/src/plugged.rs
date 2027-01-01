//! What a plug-in of the admin adds about a title (docs/plugins.md): only where nobody else knows it, in a layer of its own that comes after all others, so that it goes as soon as somebody better is found.

use crate::{Done, Item, Layer, Library, lock, reach};
use lectusplay_core::Cancel;
use lectusplay_know::{Facts, Look, Picture, Sort};
use std::sync::Arc;

const LARGEST: u64 = 8 << 20;
const LONGEST: usize = 4000;

/// A title, its show when it is an episode, and what nobody knows of it.
pub struct Lacks {
    pub item: Arc<Item>,
    pub show: Option<Arc<Item>>,
    pub about: bool,
    pub poster: bool,
    pub rating: bool,
}

impl Library {
    /// Those that Home asked about itself, or that it asks nobody about, and that still lack something. The newest first.
    pub fn lacking(&self) -> Vec<Lacks> {
        let outside = self.settings().outside;
        let k = lock(&self.known);
        let mut l: Vec<Lacks> = k
            .items
            .values()
            .filter(|x| matches!(x.item.sort, Sort::Movie | Sort::Show | Sort::Episode) && x.todo.is_none())
            .filter_map(|x| {
                let show = k.items.get(&x.item.show).filter(|_| x.item.sort == Sort::Episode);
                let asked = !outside || x.asked > 0 || show.is_some_and(|s| s.asked > 0 && s.source.0.is_empty());
                let (f, whole) = (&x.item.facts, x.item.sort != Sort::Episode);
                let l = Lacks {
                    about: f.about.is_none(),
                    poster: whole && !f.pictures.iter().any(|p| p.look == Look::Poster && !p.lost),
                    rating: whole && f.rating.is_none(),
                    show: show.map(|s| s.item.clone()),
                    item: x.item.clone(),
                };
                (asked && (l.about || l.poster || l.rating)).then_some(l)
            })
            .collect();
        l.sort_by(|a, b| b.item.added.cmp(&a.item.added).then_with(|| a.item.id.cmp(&b.item.id)));
        l
    }

    /// `poster` is an address on the internet or at the plug-in itself, whose address `typed` is. It is fetched now and kept, so nobody else asks there.
    pub fn plug(&self, id: &str, about: &str, rating: Option<f32>, poster: &str, typed: &str, cancel: &Cancel) -> Done {
        let i = self.item(id)?;
        let mut f = (*i.layers.plug).clone();
        let about: String = about.trim().chars().filter(|c| !c.is_control() || *c == '\n').take(LONGEST).collect();
        if !about.is_empty() {
            f.about = Some(about);
        }
        if let Some(r) = rating.filter(|r| (0.1..=10.).contains(r)) {
            f.rating = Some(r);
        }
        let mut wrong = Ok(());
        if !poster.is_empty() {
            match self.poster(poster, typed, cancel) {
                Ok(p) => f.pictures = vec![p],
                // The words still count.
                Err(e) => wrong = Err(e),
            }
        }
        if f != *i.layers.plug {
            lock(&self.known).change(&i.id, |_, i| i.layers.plug = f.into());
            self.done()?;
        }
        wrong
    }
    fn poster(&self, url: &str, typed: &str, cancel: &Cancel) -> Result<Picture, String> {
        let p = reach::ask(url, &[], "", &[typed], cancel)?;
        if p.code != 200 {
            return Err(format!("The picture answered with error {}.", p.code));
        }
        let b = reach::whole(p, LARGEST)?;
        let at = self.images.bring(&b)?;
        let (wide, high, _) = crate::pictures::look_at(&b).unwrap_or_default();
        Ok(Picture { look: Look::Poster, at, wide, high, ..Picture::default() })
    }
    /// Nothing of any plug-in stays.
    pub fn unplug(&self) -> Done {
        let mut k = lock(&self.known);
        let l: Vec<String> = k.items.values().filter(|x| *x.item.layers.plug != Facts::default()).map(|x| x.item.id.clone()).collect();
        for id in &l {
            k.change(id, |_, i| i.layers.plug = Layer::default());
        }
        drop(k);
        if l.is_empty() { Ok(()) } else { self.done() }
    }
}
