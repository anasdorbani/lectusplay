//! What a device does to stay with its room. All times are milliseconds; those with a date are by the clock of Home.

/// Where a room is, as Home says it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    pub at: i64,
    /// Then it is at `at`; it may be in a moment, so that all begin at once.
    pub when: i64,
    pub runs: bool,
    /// Another number: somebody moved in time, or it is another title.
    pub step: u64,
}
impl Place {
    pub fn now(&self, now: i64) -> i64 {
        if self.runs { self.at.saturating_add(now.saturating_sub(self.when).max(0)) } else { self.at }
    }
}

/// How it is with this device.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Me {
    /// Where its player is. The middle one of the last five looks: players tell it roughly.
    pub ms: i64,
    /// Which step it did already.
    pub step: u64,
    /// The picture moves.
    pub plays: bool,
    /// It has nothing to show at the moment, or is still on its way after a jump.
    pub loads: bool,
    /// Its player can go a little faster and slower.
    pub speeds: bool,
    /// It does that now.
    pub fixing: bool,
    /// How long it takes from a jump until it plays, as it was the last times; 1000 at first.
    pub cost: i64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Do {
    /// 100 is as fast as it is meant.
    Play(u32),
    /// The picture stands still.
    Stand,
    /// Goes there, and plays when the room runs.
    Jump(i64),
    /// Nothing, until it has loaded.
    Wait,
}

/// A few times a second. Nobody hears a twentieth more or less speed, a jump everybody sees.
pub fn follow(r: &Place, m: &Me, now: i64) -> Do {
    let to = r.now(now);
    let cost = if r.runs { m.cost.clamp(0, 5000) } else { 0 };
    if m.step != r.step {
        return Do::Jump(to.saturating_add(cost));
    }
    if m.loads {
        return Do::Wait;
    }
    // More than 0: it is ahead of the others.
    let d = m.ms.saturating_sub(to);
    if !r.runs || now < r.when {
        return if d.saturating_abs() > 2000 { Do::Jump(to) } else { Do::Stand };
    }
    if d > 5000 || d < if m.speeds { -1000 } else { -2000 } {
        return Do::Jump(to.saturating_add(cost));
    }
    // Whoever is ahead and stands lets the others come.
    if d > 1000 || !m.plays && d > 25 {
        return Do::Stand;
    }
    if !m.speeds {
        return if d > 500 { Do::Stand } else { Do::Play(100) };
    }
    if d.saturating_abs() <= if m.fixing { 25 } else { 80 } {
        return Do::Play(100);
    }
    // One in a hundred for each tenth of a second, at most five.
    let n = (d.saturating_abs() / 100 + i64::from(d % 100 != 0)).min(5) as u32;
    Do::Play(if d > 0 { 100 - n } else { 100 + n })
}

/// How far the clock of Home is ahead of the one here.
#[derive(Clone, Debug, Default)]
pub struct Clock {
    /// When it was asked, how long that took, and how far ahead it was.
    heard: Vec<(i64, i64, i64)>,
}
impl Clock {
    /// `sent` and `got` by the clock here, `home` is what Home said.
    pub fn heard(&mut self, sent: i64, home: i64, got: i64) {
        if got < sent {
            return;
        }
        if self.heard.len() >= 8 {
            self.heard.remove(0);
        }
        let trip = got.saturating_sub(sent);
        self.heard.push((got, trip, home.saturating_sub(sent.saturating_add(trip / 2))));
    }
    /// The quickest answer of the last ten minutes is the best one.
    fn best(&self) -> Option<&(i64, i64, i64)> {
        let last = self.heard.last()?.0;
        self.heard.iter().filter(|h| last.saturating_sub(h.0) < 600_000).min_by_key(|h| h.1)
    }
    pub fn ahead(&self) -> i64 {
        self.best().map_or(0, |h| h.2)
    }
    /// There and back.
    pub fn trip(&self) -> i64 {
        self.best().map_or(0, |h| h.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clocks() {
        let mut c = Clock::default();
        assert_eq!((c.ahead(), c.trip()), (0, 0));
        // An hour ahead; one answer took long on its way back.
        c.heard(1000, 3_601_500, 2000);
        assert_eq!((c.ahead(), c.trip()), (3_600_000, 1000));
        c.heard(3000, 3_603_020, 3040);
        c.heard(4000, 3_604_010, 5000);
        assert_eq!((c.ahead(), c.trip()), (3_600_000, 40));
        c.heard(5000, 0, 4000);
        (0..20).for_each(|i| c.heard(1_000_000 + i, 7 + 1_000_050 + i, 1_000_100 + i));
        assert_eq!(c.ahead(), 7, "what is old does not count");
    }

    #[test]
    fn strange_numbers() {
        for a in [i64::MIN, -1, 0, 1, i64::MAX] {
            for b in [i64::MIN, 0, i64::MAX] {
                let r = Place { at: a.clamp(0, 1 << 50), when: b, runs: true, step: 1 };
                follow(&r, &Me { ms: b, step: 1, cost: a, ..Me::default() }, a);
            }
        }
    }
}
