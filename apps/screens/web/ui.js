'use strict';
// Rows, panes and pages: where the highlight is and how it moves. Only what is near the screen is in the page, so a list of thousands costs a slow TV no more than a short one.

/**
 * One line of things beside each other. Either `cards`: all as wide as `step`, `fit` of them on the screen, made when they come near by `card(n)`; or `flow`: a few things that are always there.
 * A thing is {e, ok, play, light, hold}: its element, what OK and Play do, what is shown when it is highlighted, and what holding OK does.
 */
class Row {
  constructor(o) {
    this.o = o; this.high = o.high; this.at = o.at || 0; this.from = 0; this.made = {}; this.e = null;
  }
  get count() { return this.o.flow ? this.o.flow.length : this.o.count; }
  build() {
    this.e = el('div', 'row');
    this.e.style.top = this.top + 'px'; this.e.style.height = this.high + 'px';
    if (this.o.title) put(this.e, el('h2', '', this.o.title));
    if (this.o.head) put(this.e, this.o.head);
    this.strip = put(this.e, el('div', this.o.flow ? 'flow' : 'strip')).lastChild;
    if (!this.o.flow) this.strip.style.top = (this.o.title ? 58 : 10) + 'px';
    if (this.o.flow) this.o.flow.forEach((t, n) => { put(this.strip, t.e); this.mouse(t.e, n); });
    this.o.foot && put(this.e, this.o.foot);
  }
  show() {
    if (!this.e) this.build();
    if (!this.e.parentNode) put(this.pane.roll, this.e);
    this.near();
  }
  hide() { if (this.e && this.e.parentNode) this.e.parentNode.removeChild(this.e); }
  /** Makes the cards on the screen and one more on each side, and takes away those that are far. */
  near() {
    if (this.o.flow) return;
    const fit = this.o.fit, a = Math.max(0, this.from - 1), b = Math.min(this.count, this.from + fit + 2);
    for (const n in this.made) if (n < a || n >= b) { this.strip.removeChild(this.made[n].e); delete this.made[n]; }
    for (let n = a; n < b; n++) if (!this.made[n]) {
      const t = this.o.card(n);
      if (!t) continue;
      t.e.style.left = n * this.o.step + 'px';
      this.made[n] = t; put(this.strip, t.e); this.mouse(t.e, n);
    }
    this.strip.style.transform = 'translateX(' + -this.from * this.o.step + 'px)';
  }
  /** Remotes with a pointer. */
  mouse(e, n) {
    e.onmouseenter = () => { if (App.pointer) this.pane.page.to(this.pane, this.pane.rows.indexOf(this), n); };
    e.onclick = () => { this.pane.page.to(this.pane, this.pane.rows.indexOf(this), n); App.key('ok'); };
  }
  thing() { return this.o.flow ? this.o.flow[this.at] : this.made[this.at]; }
  go(n) {
    this.at = Math.max(0, Math.min(this.count - 1, n));
    if (this.o.flow) {
      // Many seasons are longer than the screen.
      const e = this.o.flow[this.at] && this.o.flow[this.at].e, over = e && this.strip ? e.offsetLeft + e.offsetWidth + 60 - this.pane.o.wide : 0;
      if (this.strip) this.strip.style.transform = over > 0 ? 'translateX(' + -over + 'px)' : '';
      return;
    }
    const fit = this.o.fit;
    if (this.at < this.from) this.from = this.at; else if (this.at > this.from + fit - 1) this.from = this.at - fit + 1;
    this.near();
  }
  /** Something in it changed: all of it anew, with the highlight where it was. */
  again() { for (const n in this.made) this.strip.removeChild(this.made[n].e); this.made = {}; if (this.e) this.near(); }
}

/** Rows below each other, of which the highlighted one lies `anchor` from the top. */
class Pane {
  constructor(o) {
    this.o = o; this.rows = []; this.at = 0;
    this.e = el('div', 'pane');
    this.e.style.cssText = 'left:' + o.left + 'px;top:' + o.top + 'px;width:' + o.wide + 'px;height:' + o.high + 'px';
    this.roll = put(this.e, el('div', 'roll')).firstChild;
  }
  set(rows) {
    this.rows.forEach(r => r.hide());
    let y = 0;
    this.rows = rows.filter(r => r.count > 0 || r.o.head);
    this.rows.forEach(r => { r.pane = this; r.top = y; y += r.high; if (r.e) r.e.style.top = r.top + 'px'; });
    this.long = y;
    this.at = Math.max(0, Math.min(this.at, this.rows.length - 1));
    if (this.rows.length && !this.rows[this.at].count) this.move(1);
    this.draw();
  }
  get row() { return this.rows[this.at]; }
  draw() {
    const r = this.row, high = this.o.high;
    let y = r ? Math.max(0, r.top - (this.o.anchor || 0)) : 0;
    if (this.o.end) y = Math.max(0, Math.min(y, this.long - high));
    // A row that is wholly on the screen from the start moves nothing.
    if (r && r.top + r.high <= high) y = 0;
    this.roll.style.transform = 'translateY(' + -y + 'px)';
    this.rows.forEach(x => { if (x.top + x.high > y - 200 && x.top < y + high + 200) x.show(); else x.hide(); });
  }
  /** Up or down to the next row with something in it; false at the end. */
  move(by) {
    let n = this.at + by;
    while (this.rows[n] && !this.rows[n].count) n += by;
    if (!this.rows[n]) return false;
    const was = this.row;
    this.at = n;
    // In a grid the column stays.
    if (was && was.o.grid && this.row.o.grid) this.row.go(was.at);
    return true;
  }
}

class Page {
  constructor(o) {
    o = o || {};
    this.place = o.place || ''; this.menu = o.menu !== false; this.panes = []; this.pane = null;
    this.e = el('div', 'page come');
  }
  add(pane) { pane.page = this; this.panes.push(pane); put(this.e, pane.e); if (!this.pane) this.pane = pane; return pane; }
  /** Puts the highlight on what is chosen now. */
  mark() {
    if (this !== App.page || App.panel) return;
    const r = this.pane && this.pane.row;
    if (!r || !r.count) return App.mark(null);
    this.pane.draw(); r.go(r.at);
    const t = r.thing();
    App.mark(App.menu.on ? null : t && t.e);
    if (t && t.light) t.light();
  }
  to(pane, row, n) { this.pane = pane; pane.at = row; pane.row.go(n); App.menu.close(); this.mark(); }
  key(k) {
    const p = this.pane, r = p && p.row;
    if (!r || !r.count) { if (k === 'left' && this.menu) App.menu.open(); return k === 'back' ? this.back() : undefined; }
    const t = r.thing(), n = this.panes.indexOf(p);
    if (k === 'left') {
      if (r.at > 0) r.go(r.at - 1);
      else if (this.side(n, -1)) this.pane = this.side(n, -1);
      else { if (this.menu) App.menu.open(); return; }
    } else if (k === 'right') {
      if (r.at < r.count - 1) r.go(r.at + 1);
      else if (this.side(n, 1)) this.pane = this.side(n, 1); else return;
    } else if (k === 'up') { if (!p.move(-1)) return; } else if (k === 'down') { if (!p.move(1)) return; }
    else if (k === 'ok') { if (t && t.ok) t.ok(); return; }
    else if (k === 'play' || k === 'toggle') { if (t && (t.play || t.ok)) (t.play || t.ok)(); return; }
    else if (k === 'back') return this.back();
    this.mark();
  }
  side(n, by) { const p = this.panes[n + by]; return p && p.rows.some(r => r.count) ? p : null; }
  /** What is highlighted, when holding OK does something there. */
  held() { const r = this.pane && this.pane.row, t = r && r.count && r.thing(); return t && t.hold ? t : null; }
  back() { App.back(); }
  /** It is on top again: something may have been watched. */
  again() {}
  end() {}
  /** Grey shapes, when it takes longer than nobody notices; `left` and `top` with the sizes of rows of posters. */
  wait(top, wide, high, step) {
    clearTimeout(this.soon);
    this.soon = setTimeout(() => {
      const b = this.bones = el('div', 'bones');
      b.style.top = top + 'px'; b.style.height = 1080 - top + 'px';
      for (let n = 0; n < 9; n++) { const i = put(b, el('i')).lastChild; i.style.cssText = 'left:' + n * step + 'px;top:58px;width:' + wide + 'px;height:' + high + 'px'; }
      put(this.e, b);
    }, 120);
  }
  there() { clearTimeout(this.soon); if (this.bones) this.e.removeChild(this.bones); this.bones = null; }
  /** One sentence in the place of everything. */
  say(words) { this.there(); if (this.said) this.e.removeChild(this.said); this.said = words ? put(this.e, el('p', 'say come', words)).lastChild : null; }
}

/** A list that lies over the right side: [{name, picked, ok}]. */
class Panel {
  constructor(title, choices, story) {
    this.e = put(el('div', 'panel come'), el('h2', story ? 'cut' : '', title), story ? el('p', 'story', story) : null);
    this.pane = new Pane(story ? { left: 208, top: 560, wide: 692, high: 470, anchor: 380, end: true } : { left: 208, top: 170, wide: 692, high: 860, anchor: 380, end: true });
    this.pane.page = this;
    put(this.e, this.pane.e);
    this.pane.at = Math.max(0, choices.findIndex(c => c.picked));
    this.pane.set(choices.map(c => {
      const e = put(el('div', 'choice'), el('span', 'cut', c.name), c.picked ? icon('check', 34) : null);
      return new Row({ high: 84, flow: [{ e, ok: () => { App.shut(); c.ok(); } }] });
    }));
    this.pane.rows.forEach(r => { r.high = 84; });
  }
  to(pane, row) { pane.at = row; this.mark(); }
  mark() { this.pane.draw(); App.mark(this.pane.row && this.pane.row.thing().e); }
  key(k) {
    if (k === 'up' || k === 'down') { this.pane.move(k === 'up' ? -1 : 1); this.mark(); }
    else if (k === 'ok') this.pane.row.thing().ok();
    else if (k === 'back' || k === 'left') App.shut();
  }
}

/** A sentence at the edge for 8 seconds, over whatever is open. */
function note(name, words) {
  const e = put(el('div', 'note come'), icon(name, 34), el('span', '', words));
  [].slice.call(App.e.querySelectorAll('.note')).forEach(x => App.e.removeChild(x));
  put(App.e, e); setTimeout(() => { if (e.parentNode) App.e.removeChild(e); }, 8000);
}

/** The buttons under the line of a player, the same for movies, episodes and channels: what it is, moving and playing, how it plays. */
const Bar = {
  add: (page, l) => (side, name, tip, ok) => {
    const e = put(el('div', 'ic'), name ? icon(name, 38) : el('b', '', tip), name ? el('span', 'tip', tip) : null), k = l.length;
    e.onclick = () => { page.at = k; page.mark(); ok(); }; e.onmouseenter = () => { if (App.pointer) { page.at = k; page.mark(); } };
    l.push({ e, ok, side, name: name || 'about' });
    return e;
  },
  fill(bar, l) { empty(bar); ['left', 'middle', 'right'].forEach(s => { const d = put(bar, el('div', s)).lastChild; l.forEach(t => { if (t.side === s) put(d, t.e); }); }); },
  play: l => l.findIndex(t => t.name === 'play' || t.name === 'pause'),
};

// ---- things

function button(name, words, ok, main) {
  const e = el('div', 'btn ring' + (main ? ' main' : '') + (words ? '' : ' round'));
  if (name) put(e, icon(name, 32));
  if (words) put(e, el('span', '', words));
  return { e, ok };
}
/** Only an icon; its name stands under it while it is highlighted. */
function round(name, tip, ok) { const b = button(name, '', ok); put(b.e, el('span', 'tip', tip)); return b; }

/** A picture with what is said about it. `o`: src, wide, high, name, under, low (words in the picture), part (0 to 1), seen, face. */
function card(o) {
  const e = el('div', 'card' + (o.face ? ' mid face' : '')), f = el('div', 'frame ring'), s = el('div', 'shot');
  e.style.width = o.wide + 'px'; f.style.height = o.high + 'px'; s.style.height = o.high + 'px';
  if (o.face) { e.style.overflow = 'visible'; f.style.cssText += ';width:' + o.high + 'px;margin:0 auto;border-radius:50%'; }
  // The name stands there until the picture is, and stays when there is none.
  put(s, o.face ? el('span', '', o.name.split(/\s+/).map(w => w[0]).slice(0, 2).join('').toUpperCase()) : el('div', 'none', o.none || o.name || ''));
  if (o.src) put(s, img(o.src));
  if (o.low || o.part) {
    const l = el('div', 'low', o.low || '');
    if (o.part) { const b = put(l, el('div', 'bar')).lastChild; put(b, el('i')).firstChild.style.width = Math.round(Math.min(1, o.part) * 100) + '%'; }
    put(s, l);
  }
  if (o.seen) put(s, put(el('div', 'seen'), icon('check', 26)));
  put(e, put(f, s));
  if (o.name && o.below) put(e, el('div', 'name cut', o.name));
  if (o.under) put(e, el('div', 'under cut', o.under));
  return e;
}

// ---- the light behind the pages

/** Only the colours of a poster. A filter would do the same, but slow TVs draw that anew all the time. */
function soft(i) {
  let from = i, w = i.naturalWidth, h = w * 860 / 1421, y = (i.naturalHeight - h) * 0.3;
  [[12, 7], [96, 58], [480, 290]].forEach(s => {
    const c = el('canvas', 'soft'), g = c.getContext('2d');
    c.width = s[0]; c.height = s[1];
    g.imageSmoothingEnabled = true; g.imageSmoothingQuality = 'high';
    g.drawImage(from, 0, y, w, h, 0, 0, s[0], s[1]);
    from = c; w = s[0]; h = s[1]; y = 0;
  });
  return from;
}
const Light = {
  e: el('div'), now: '', soon: 0,
  /** What was asked for last counts, once the highlight rests. */
  set(src, small) {
    clearTimeout(Light.soon);
    if (src === Light.now) return;
    Light.soon = setTimeout(() => {
      Light.now = src;
      const old = Light.e.querySelectorAll('img, canvas');
      const gone = () => { for (let i = 0; i < old.length; i++) { const o = old[i]; o.classList.remove('on'); setTimeout(() => { if (o.parentNode) o.parentNode.removeChild(o); }, 800); } };
      if (!src) return gone();
      const i = img(src);
      i.onload = () => {
        if (Light.now !== src) return;
        const e = small ? soft(i) : i;
        // Once it is in the page its style counts, and only then it can fade in.
        put(Light.e, e); void e.offsetWidth;
        e.classList.add('on'); gone();
      };
    }, 250);
  },
  of(i) { const w = Title.wide(i, 1280); Light.set(w || Title.poster(i, 100), !w); }
};
Light.e.id = 'light';

// ---- the menu

const Menu = {
  e: el('div'), on: false, at: 1, l: [],
  build() {
    Menu.e.id = 'menu';
    const m = put(Menu.e, el('div', 'mark')).lastChild;
    put(m, mark(42));
    const add = (name, words, place, go) => {
      const e = put(el('div', 'go'), icon(name, 36), el('span', '', words)), n = Menu.l.length;
      e.onmouseenter = () => { if (App.pointer) { Menu.open(); Menu.at = n; Menu.mark(); } };
      e.onclick = () => { Menu.at = n; Menu.close(); go(); };
      Menu.l.push({ e, place, go }); put(Menu.e, e);
    };
    add('search', 'Search', 'search', () => App.root(new Search()));
    add('home', 'Home', 'home', () => App.root(new Shelf('home')));
    add('live', 'Live TV', 'live', () => App.root(new Live()));
    add('film', 'Movies', 'films', () => App.root(new Shelf('films')));
    add('shows', 'Shows', 'shows', () => App.root(new Shelf('shows')));
    add('music', 'Music', 'music', () => App.root(new MusicPage()));
    add('photos', 'Photos', 'photos', () => App.root(new PhotoPage()));
    add('heart', 'My list', 'yours', () => App.root(new Grid({ place: 'yours', title: 'My list', none: 'Nothing here yet. The heart on a title puts it here.', more: { isFavorite: true, includeItemTypes: 'Movie,Video,Series', recursive: true } })));
    add('sound', 'Playing', 'playing', () => App.open(new Playing()));
    add('person', 'Who is watching', 'who', () => App.who(true));
    ['live', 'music', 'photos', 'playing'].forEach(p => Menu.has(p, false));
  },
  /** A place with nothing in it is not in the menu. */
  has(place, yes) {
    let y = 142;
    Menu.l.forEach(m => {
      if (m.place === place) m.off = !yes;
      m.e.style.display = m.off ? 'none' : '';
      m.e.style.top = (m.place === 'who' ? 958 : y) + 'px';
      if (!m.off) y += 72;
    });
  },
  open() { if (Menu.on) return; Menu.on = true; Menu.e.classList.add('on'); Menu.at = Math.max(0, Menu.l.findIndex(m => m.place === App.page.place)); Menu.mark(); },
  close() { if (!Menu.on) return; Menu.on = false; Menu.e.classList.remove('on'); },
  mark() { App.mark(Menu.l[Menu.at].e); },
  /** Which place the page belongs to. */
  here(place) { Menu.l.forEach(m => m.e.classList.toggle('here', m.place === place)); },
  key(k) {
    if (k === 'up' || k === 'down') {
      let n = Menu.at;
      do n += k === 'up' ? -1 : 1; while (Menu.l[n] && Menu.l[n].off);
      if (Menu.l[n]) Menu.at = n;
      Menu.mark();
    }
    else if (k === 'ok') { const go = Menu.l[Menu.at].go; Menu.close(); go(); }
    else if (k === 'right') { Menu.close(); App.page.mark(); }
    else if (k === 'back') { if (App.pages.length > 1) { Menu.close(); App.back(); } else if (App.page.place === 'home') App.leave(); else { Menu.close(); App.root(new Shelf('home')); } }
  }
};
