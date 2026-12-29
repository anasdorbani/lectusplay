//! Live TV as the TV app sorts it: smaller groups inside a group, and the service's own categories.
use super::library::{Core, GroupOut, TitleOut, plain};
use lectusplay_core as core;
use lectusplay_core::{Catalog, Filter, Kind, Order};
use std::collections::HashSet;

fn genre(group: &str) -> Option<u8> {
    group.strip_prefix('g')?.parse().ok().filter(|g| (*g as usize) < core::GENRES.len())
}
fn list(c: &Catalog, group: &str, by_name: bool) -> Vec<core::Title> {
    let order = if by_name { Order::Name } else { Order::Service };
    let category = group.strip_prefix('c').and_then(|n| n.parse().ok());
    c.list_titles(&Filter { kind: Kind::Live, genre: genre(group), category, order, ..Default::default() }, 0, usize::MAX).0
}

/// The groups inside one such as Sports, the largest first; none when they would not help. `code` is that of the group they are in.
pub fn live_smaller(core: &Core, group: String) -> Vec<GroupOut> {
    let Some(g) = genre(&group) else { return vec![] };
    core.all().channel_groups(g).into_iter().map(|x| GroupOut { name: x.name, code: group.clone(), count: x.channels.len() as u32 }).collect()
}

/// The channels of a smaller group.
pub fn live_inside(core: &Core, group: String, name: String, by_name: bool) -> Vec<TitleOut> {
    let c = core.all();
    let Some(x) = genre(&group).and_then(|g| c.channel_groups(g).into_iter().find(|x| x.name == name)) else { return vec![] };
    let mine: HashSet<u32> = x.channels.into_iter().collect();
    list(&c, &group, by_name).into_iter().filter(|t| mine.contains(&t.number)).map(plain).collect()
}

/// The channel categories as the service has them, in its order. A name says its language when it does not already.
pub fn live_categories(core: &Core) -> Vec<GroupOut> {
    let c = core.all();
    let named = |x: &core::Category| match core::LANGUAGES.get(x.language as usize) {
        Some(l) if x.language > 0 && !x.name.contains(l) => format!("{}, {l}", x.name),
        _ => x.name.clone(),
    };
    c.categories().iter().enumerate().filter(|(_, x)| x.kind == Kind::Live && !x.adult && x.count > 0).map(|(i, x)| GroupOut { name: named(x), code: format!("c{i}"), count: x.count }).collect()
}

/// How many bytes are free where this folder is; -1 when it can't be told.
pub fn free_bytes(folder: String) -> i64 {
    free(&folder).unwrap_or(-1)
}
#[cfg(unix)]
#[allow(clippy::unnecessary_cast)] // the two numbers are not as wide on every system
fn free(folder: &str) -> Option<i64> {
    let path = std::ffi::CString::new(folder).ok()?;
    let mut s = std::mem::MaybeUninit::<libc::statvfs>::zeroed();
    // SAFETY: the path ends with a zero, and s is as large as the system expects.
    let s = unsafe { (libc::statvfs(path.as_ptr(), s.as_mut_ptr()) == 0).then(|| s.assume_init()) }?;
    Some(s.f_bavail as i64 * s.f_frsize as i64)
}
#[cfg(windows)]
fn free(folder: &str) -> Option<i64> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetDiskFreeSpaceExW(folder: *const u16, free: *mut u64, all: *mut u64, free_of_all: *mut u64) -> i32;
    }
    let path: Vec<u16> = folder.encode_utf16().chain([0]).collect();
    let mut n = 0u64;
    // SAFETY: the path ends with a zero, and the system takes null for what is not asked.
    (unsafe { GetDiskFreeSpaceExW(path.as_ptr(), &mut n, std::ptr::null_mut(), std::ptr::null_mut()) } != 0).then_some(n as i64)
}

/// The languages or regions of the channels, for the chips: first the person's own, given as codes ("fr-CA") or names, then the largest. None when there are not at least two.
pub fn live_regions(core: &Core, own: Vec<String>) -> Vec<GroupOut> {
    core.all().regions(&core::own_languages(&own)).into_iter().map(|(l, n)| GroupOut { name: core::region_name(l).into(), code: String::new(), count: n }).collect()
}
