'use strict';

class Search extends Page {
  constructor() {
    super({ place: 'search' });
    this.typed = ''; this.box = el('div', 'typed');
    this.box.style.cssText = 'position:absolute;left:156px;top:54px;width:544px';
    put(this.e, this.box);
    const keys = 'abcdefghijklmnopqrstuvwxyz0123456789'.split('').concat('space', 'erase'), rows = [];
    for (let n = 0; n < keys.length; n += 6) rows.push(new Row({ high: 80, grid: true, flow: keys.slice(n, n + 6).map(k => {
      const e = k.length > 1 ? put(el('div', 'key'), icon(k, 34)) : el('div', 'key', k);
      if (k.length > 1) e.style.width = '268px';
      return { e, ok: () => this.press(k) };
    }) }));
    this.keys = this.add(new Pane({ left: 130, top: 160, wide: 600, high: 640 }));
    this.keys.set(rows);
    this.found = this.add(new Pane({ left: 760, top: 44, wide: 1160, high: 1036 }));
    Light.set(''); this.draw(); this.begin();
  }
  /** Until somebody types: rows like those of Home. */
  begin() {
    const n = this.asked = (this.asked || 0) + 1, get = (title, path, more) => { more.fields = FIELDS; return Home.list(path, more).then(l => ({ title, l }), () => ({ title, l: [] })); };
    const news = (title, type) => get(title, '/Items/Latest', { includeItemTypes: type, limit: 20, groupItems: true });
    if (!this.start) this.start = Promise.all([news('New movies', 'Movie'), news('New shows', 'Series'), get('My list', '/Items', { isFavorite: true, includeItemTypes: 'Movie,Video,Series', recursive: true, limit: 20 })]);
    this.start.then(all => {
      if (n !== this.asked) return;
      this.found.at = 0;
      this.found.set(all.filter(x => x.l.length).map(x => new Row({ title: x.title, high: 469, fit: 4, step: 262, count: x.l.length, card: k => poster(x.l[k], 230, i => Light.of(i), { below: true }) })));
      this.mark();
    });
  }
  draw() { empty(this.box); put(this.box, document.createTextNode(this.typed), el('b')); }
  press(k) {
    this.typed = k === 'erase' ? this.typed.slice(0, -1) : k === 'space' ? this.typed && this.typed + ' ' : (this.typed + k).slice(0, 60);
    this.draw();
    clearTimeout(this.soon);
    this.soon = setTimeout(() => this.look(), 300);
  }
  look() {
    const t = this.typed.trim(), n = this.asked = (this.asked || 0) + 1;
    if (!t) { this.say(''); if (this.pane === this.found) this.pane = this.keys; this.begin(); return; }
    const m = new Many('/Items', { searchTerm: t, includeItemTypes: 'Movie,Video,Series,Episode,MusicAlbum,MusicArtist,PhotoAlbum', recursive: true }, i => Light.of(i), 230, 262, 4);
    m.first().then(() => {
      // Only what was typed last counts.
      if (n !== this.asked) return;
      this.found.at = 0; this.found.set(m.lines(''));
      this.say(m.count ? '' : 'Nothing found');
      if (this.said) this.said.style.cssText = 'left:786px;top:70px';
      if (this.pane === this.found && !m.count) this.pane = this.keys;
      this.mark();
    });
  }
  key(k) {
    if (k.slice(0, 7) === 'letter ') return this.press(k[7] === ' ' ? 'space' : k[7]);
    if (k === 'erase') return this.typed ? this.press('erase') : this.back();
    if (/^\d$/.test(k)) return this.press(k);
    super.key(k);
  }
}
