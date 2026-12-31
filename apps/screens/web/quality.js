'use strict';
// How large a movie comes: as somebody chose, or smaller by itself when the line is too slow. And why something does not play, in the words of Home.

const Quality = {
  /** Lines of the picture, the most bits a second, and the name. */
  ALL: [[2160, 25e6, '4K'], [1080, 10e6, 'Full HD'], [720, 4e6, 'HD'], [480, 1.5e6, 'Small']],
  GENERAL: 'This TV cannot play this movie.',
  /** What was chosen on this TV, or null for what is best. */
  chosen() { const h = +Kept.get('quality'); return Quality.ALL.filter(q => q[0] === h)[0] || null; },
  /** The smaller of two; null is no limit. */
  least(a, b) { return !a || b && b[0] < a[0] ? b : a; },
  /** The sizes that are less than what this source has. */
  below(source) {
    const v = source.MediaStreams.filter(s => s.Type === 'Video')[0] || {}, bits = source.Bitrate || 0;
    return Quality.ALL.filter(q => v.Height > q[0] + 8 || v.Width > q[0] * 16 / 9 + 8 || bits > q[1]);
  },
  /** One step less than what plays now, or undefined. */
  lower(source, now) {
    const bits = Math.min(source.Bitrate || Infinity, now ? now[1] : Infinity);
    return Quality.below(source).filter(q => (!now || q[0] < now[0]) && q[1] <= bits * 0.7)[0];
  },
  panel(p) {
    // By hand it begins with the best way again, whatever did not play before.
    const chosen = Quality.chosen(), pick = q => () => { Kept.set('quality', q ? String(q[0]) : ''); p.room = null; p.step = 0; p.again(); };
    const l = Quality.below(p.src).map(q => ({ name: q[2], picked: q === chosen, ok: pick(q) }));
    App.show(new Panel('Quality', [{ name: 'Automatic' + (!chosen && p.room ? ', now ' + p.room[2] : ''), picked: !l.some(c => c.picked), ok: pick(null) }].concat(l)));
  },

  /** What Home says when the player gave up: the same is asked for once more, as only then the reason can be read. */
  why(p) {
    const at = p.v.src, from = p.from || 0, general = Quality.GENERAL;
    const get = (u, head) => fetch(u, { cache: 'no-store', headers: head || {} }).then(r => {
      if (r.ok) return r;
      return r.json().then(j => j, () => ({})).then(j => { throw { code: r.status, why: j.why }; });
    });
    const first = (text, base) => new URL(text.split('\n').filter(l => l && l[0] !== '#')[0], base).href;
    /** The piece at this place of the movie. */
    const piece = (text, base) => {
      let t = 0, long = 0, last = '';
      for (const l of text.split('\n')) {
        if (l.indexOf('#EXTINF:') === 0) long = parseFloat(l.slice(8)) || 0;
        else if (l && l[0] !== '#') { last = l; t += long; if (t > from) break; }
      }
      return new URL(last, base).href;
    };
    const read = (u, next) => get(u).then(r => r.text()).then(t => next(t, u));
    const ask = !at ? Promise.resolve() : p.direct ? get(at, { Range: 'bytes=0-0' }) : read(at, first).then(u => read(u, piece)).then(u => get(u));
    return Promise.race([ask, new Promise(ok => setTimeout(ok, 15000))]).then(() => general, e => {
      if (!e.code) return 'Home does not answer. Is it switched on?';
      if (e.code === 404) return e.why === 'file' ? 'The file of this movie is not there. Is its disk on?' : general;
      // A sentence, not a word for programs.
      return /\s/.test(e.why || '') ? e.why : general;
    });
  },
  /** When Home does not even offer a way. */
  never(source) {
    const why = (source.LectusWhy || [])[0], cannot = source.LectusCannot;
    return (why ? why.replace(/^The device/, 'This TV') : 'This TV cannot play this movie as it is.') + ' ' + (cannot || 'Home cannot change it.');
  }
};

/** Counts how often and how long the picture stands still for want of more. */
class Stalls {
  constructor() { this.l = []; this.at = 0; this.quiet = Date.now(); }
  /** After a jump, or when nothing could be done: not before so many milliseconds. */
  rest(ms) { this.at = 0; this.quiet = Math.max(this.quiet, Date.now() + ms); }
  look(waits) {
    const t = Date.now();
    if (waits && t > this.quiet) { if (!this.at) this.at = t; } else if (this.at) { if (t - this.at > 400) this.l.push([t, t - this.at]); this.at = 0; }
    this.l = this.l.filter(x => t - x[0] < 120000);
    const now = this.at ? t - this.at : 0;
    return now > 8000 || now > 400 && this.l.length > 1 || this.l.reduce((n, x) => n + x[1], now) > 10000;
  }
}
