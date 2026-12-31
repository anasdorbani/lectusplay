//! Collections: films of one set by themselves, and those somebody made.

use crate::known::{Kept, Known, number};
use crate::tree::hex;
use crate::{Item, merge};
use lectusplay_core::folder::same;
use lectusplay_know::{Facts, Look, Sort};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

#[derive(Default)]
struct New {
    name: Option<String>,
    /// Its number outside.
    key: String,
    members: Vec<String>,
}

/// Makes the collections again from the films as they are now.
pub fn gather(k: &mut Known) {
    let mut l: BTreeMap<String, New> = BTreeMap::new();
    if k.sets {
        // Some films know only the name of the set, others its number, too.
        let mut films: Vec<(&Arc<Item>, &(String, String))> = k.items.values().filter(|x| x.item.sort == Sort::Movie).filter_map(|x| Some((&x.item, x.item.facts.collection.as_ref()?))).collect();
        films.sort_by(|a, b| (a.0.facts.year, &a.0.facts.date, &a.0.id).cmp(&(b.0.facts.year, &b.0.facts.date, &b.0.id)));
        let numbers: HashMap<String, &str> = films.iter().filter(|f| !f.1.1.is_empty()).map(|f| (same(&f.1.0), f.1.1.as_str())).collect();
        for (i, (name, key)) in films {
            let key = if key.is_empty() { numbers.get(&same(name)).copied().unwrap_or("") } else { key };
            let by = if key.is_empty() { same(name) } else { key.to_string() };
            if by.is_empty() {
                continue;
            }
            let n = l.entry(hex(&number(&format!("set\n{by}")))).or_default();
            n.name.get_or_insert_with(|| name.clone());
            n.key = key.into();
            n.members.push(i.id.clone());
        }
        l.retain(|_, n| n.members.len() > 1);
    }
    let mut files: Option<HashMap<String, String>> = None;
    for (id, s) in &k.hand.sets {
        if s.gone {
            l.remove(id);
        } else if let Some(m) = &s.members {
            let mut members = vec![];
            for x in m {
                // A film that has another number now is found by its files.
                let now = if k.items.contains_key(x) {
                    Some(x.clone())
                } else {
                    files.get_or_insert_with(|| k.items.values().flat_map(|k| k.item.files.iter().map(|f| (f.id.clone(), k.item.id.clone()))).collect()).get(x).cloned()
                };
                members.extend(now.filter(|n| !members.contains(n)));
            }
            l.entry(id.clone()).or_default().members = members;
        }
    }

    let old: Vec<String> = k.items.values().filter(|x| x.item.sort == Sort::Collection && !l.contains_key(&x.item.id)).map(|x| x.item.id.clone()).collect();
    for id in old {
        k.items.remove(&id);
        k.dirty_items.insert(id);
        k.new_shape = true;
    }
    for (id, n) in l {
        let was = k.items.get(&id);
        let first = |look| n.members.iter().filter_map(|m| k.items.get(m)).find_map(|x| x.item.facts.pictures.iter().find(|p| p.look == look).cloned());
        let name = Facts { name: n.name, pictures: [Look::Poster, Look::Backdrop].into_iter().filter_map(first).collect(), ..Facts::default() };
        let mut i =
            Item { id: id.clone(), sort: Sort::Collection, added: n.members.iter().filter_map(|m| k.items.get(m)).map(|x| x.item.added).max().unwrap_or(0), members: n.members, ..Item::default() };
        i.layers.name = name.into();
        i.layers.hand = k.hand.facts.get(&id).map(|f| f.1.clone()).unwrap_or_default().into();
        let source = if n.key.is_empty() { Default::default() } else { ("set".to_string(), n.key) };
        let mut new = Kept { source, ..Kept::default() };
        if let Some(w) = was.filter(|w| w.source == new.source) {
            i.layers.outside = w.item.layers.outside.clone();
            (new.asked, new.level, i.sure) = (w.asked, w.level, w.item.sure);
        }
        new.order = merge::finish(&mut i);
        if was.is_some_and(|w| *w.item == i) {
            continue;
        }
        k.new_shape |= was.is_none_or(|w| w.order != new.order);
        new.item = Arc::new(i);
        k.items.insert(id.clone(), new);
        k.dirty_items.insert(id.clone());
        k.new_facts.insert(id);
    }
}
