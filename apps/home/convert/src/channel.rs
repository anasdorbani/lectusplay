//! Channels: they come in as they are sent, without an end and without a way back, so nothing of them can be tried twice.

use crate::converter::NO_FFMPEG;
use crate::tools::{Has, ffmpeg, run};
use crate::way::{Chain, NOTHING, Way, encode};
use crate::*;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

/// A key frame at least so often, as pieces begin with one.
const STEP: u32 = 2;

/// How ffmpeg makes a channel anew: `before` stands in front of what it reads, `after` behind it. It counts as one more film as long as this is held.
pub struct Live {
    pub program: PathBuf,
    pub before: Vec<String>,
    pub after: Vec<String>,
    owner: Arc<Converter>,
}
impl Drop for Live {
    fn drop(&mut self) {
        self.owner.channels.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Converter {
    /// For a channel that begins as this file does. Nothing when its picture can stay as it is.
    pub fn live(self: &Arc<Self>, begin: &Path, can: &Can) -> Result<Option<Live>, String> {
        let (t, has) = self.program().ok_or(NO_FFMPEG)?;
        let mut i = probe(&t, begin)?;
        // How large the file is says nothing about a channel.
        (i.bitrate, i.ms) = (0, 0);
        let plan = decide(&i, can, &Want::default(), &self.settings());
        let VideoDo::To(to) = &plan.video else { return Ok(None) };
        self.channel_room()?;
        let mut live = Live { program: t.ffmpeg.clone(), before: vec![], after: vec![], owner: self.clone() };
        let from = i.picture().ok_or("There is no picture in it.")?;
        let ways = self.ways(&i, to);
        // Which one works is found out with its beginning, and only once for each kind of picture.
        let way = ways.into_iter().find(|w| {
            let good = *w == NOTHING || self.worked(*w, &i) || self.goes(&t, &has, begin, from, to, *w);
            if good {
                self.works_well(*w, &i)
            } else {
                self.is_bad(*w, &i)
            }
            good
        });
        let way = way.ok_or("This computer cannot convert this channel.")?;
        let set = self.settings();
        let mut after = self.picture(&has, from, to, way);
        after.extend(encode(way, to, set.quality, self.threads(), self.hurry(), true));
        after.extend(["-force_key_frames".into(), format!("expr:gte(t,n_forced*{STEP})")]);
        (live.before, live.after) = (way.before(&set.device, self.threads()), after);
        Ok(Some(live))
    }
    fn picture(&self, has: &Has, from: &Stream, to: &Picture, way: Way) -> Vec<String> {
        let chain = Chain { way, has, from, to, start: 0., burn: None };
        ["-filter_complex".into(), chain.words("0:v:0"), "-map".into(), "[v]".into()].into()
    }
    fn goes(&self, t: &Tools, has: &Has, begin: &Path, from: &Stream, to: &Picture, way: Way) -> bool {
        let set = self.settings();
        let mut c = ffmpeg(t, false);
        c.args(way.before(&set.device, self.threads())).args(crate::tools::input(begin)).args(self.picture(has, from, to, way));
        c.args(encode(way, to, set.quality, self.threads(), 0, true)).args(["-an", "-sn", "-frames:v", "5", "-f", "null", "-"]);
        run(&mut c, Duration::from_secs(6), 1 << 16, &|| false).is_ok()
    }
}
