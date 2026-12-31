'use strict';
// Home, Movies, Shows and My list: rows and grids of posters.

/** The words of what is highlighted, over its picture. */
function tell(i, short) {
  const e = el('div', 'tell'), logo = Title.logo(i), h = el('h1', short ? 'cut' : 'two', Title.name(i));
  put(e, h);
  // The logo takes the place of the words once it is there.
  if (logo) { const l = img(logo); l.className = 'art'; l.onload = () => { if (h.parentNode) e.replaceChild(l, h); }; }
  if (i.Type === 'Episode') put(e, el('p', 'semi', i.Name)).lastChild.style.cssText = 'font-size:34px;line-height:46px;margin-top:14px';
  put(e, Title.facts(i)).lastChild.style.marginTop = '14px';
  if (i.Overview) put(e, el('p', 'about two', i.Overview)).lastChild.style.marginTop = '14px';
  return e;
}
/** A poster; `on(i)` is what happens when it is highlighted. */
function poster(i, wide, on, more) {
  const at = Title.reached(i), o = { src: Title.poster(i, wide > 200 ? 300 : 200), wide, high: /^(Music|PhotoA)/.test(i.Type) ? wide : wide * 1.5, none: Title.name(i), name: Title.name(i), seen: Title.seen(i) };
  if (at || i.Type === 'Episode') { o.low = i.Type === 'Episode' ? Title.number(i) : long(Math.max(60, Title.long(i) - at)) + ' left'; o.part = Title.long(i) ? at / Title.long(i) : 0; }
  for (const k in more || {}) o[k] = more[k];
  return { e: card(o), light: () => on && on(i), ok: () => openTitle(i), play: () => play(i) };
}
/** The page of a title. */
function openTitle(i) { const Of = { Episode: EpisodePage, MusicAlbum: AlbumPage, MusicArtist: ArtistPage, PhotoAlbum: PhotoPage }[i.Type] || TitlePage; App.open(new Of(i)); }
/** What Play does on a poster: a show goes on where it was. */
function play(i, at) {
  if (i.Type === 'MusicAlbum') return songs(i).then(l => Music.play(l));
  if (/^(Music|PhotoA)/.test(i.Type)) return openTitle(i);
  if (i.Type !== 'Series') return App.open(new Player(i, at));
  nextOf(i.Id).then(e => { if (e) App.open(new Player(e)); });
}
/** The episode that comes next in a show, or its first one. */
function nextOf(id) {
  return Home.list('/Shows/NextUp', { seriesId: id, enableResumable: true, limit: 1, fields: 'Overview' })
    .then(l => l.length ? l : Home.list('/Shows/' + id + '/Episodes', { limit: 1, fields: 'Overview' })).then(l => l[0]);
}

const FIELDS = 'Overview,Genres,ChildCount';

/** Rows of `wide` posters each, for a list of any length: what is not there yet is asked for when it comes near. With `make(i, n)` and `tall` they are something else than posters. */
class Many {
  constructor(path, more, on, wide, step, fit, under) {
    this.path = path; this.more = more; this.on = on; this.wide = wide; this.step = step; this.fit = fit; this.under = under !== false; this.got = {}; this.asked = {}; this.count = 0;
  }
  first() { return this.part(0); }
  part(n) {
    if (this.asked[n]) return this.asked[n];
    const more = { startIndex: n * 60, limit: 60, fields: FIELDS };
    for (const k in this.more) more[k] = this.more[k];
    return this.asked[n] = Home.media(this.path, more).then(r => {
      r.Items.forEach((i, k) => { this.got[n * 60 + k] = i; });
      this.count = r.TotalRecordCount;
      (this.rows || []).forEach(x => { if (x.e) x.near(); });
      if (this.came) this.came();
    }, () => { delete this.asked[n]; });
  }
  lines(title) {
    const high = this.tall || this.wide * 1.5 + (this.under ? 76 : 34);
    this.rows = [];
    for (let a = 0; a < this.count; a += this.fit) this.rows.push(new Row({
      title: a ? '' : title, high: high + (a || !title ? 0 : 48), grid: true, fit: this.fit, step: this.step, count: Math.min(this.fit, this.count - a),
      card: n => {
        const i = this.got[a + n];
        if (!i) { this.part(Math.floor((a + n) / 60)); return null; }
        return this.make ? this.make(i, a + n) : poster(i, this.wide, this.on, { below: this.under });
      }
    }));
    return this.rows;
  }
  /** All of them beside each other. */
  row(title, high, make) {
    const r = new Row({ title, high, fit: this.fit, step: this.step, count: this.count, card: n => { if (this.got[n]) return make(this.got[n]); this.part(Math.floor(n / 60)); return null; } });
    this.rows = [r];
    return r;
  }
}

/** Home, Movies and Shows: the highlighted title large, its picture behind, rows below. */
class Shelf extends Page {
  constructor(place) {
    super({ place });
    this.words = el('div');
    this.words.style.cssText = 'position:absolute;left:156px;top:0;width:1300px;height:500px;display:flex;align-items:flex-end';
    put(this.e, this.words);
    this.rows = this.add(new Pane({ left: 130, top: 528, wide: 1790, high: 552 }));
    this.wait(528, 200, 300, 216);
    this.load();
  }
  /** The rows of each place: a name, and where it comes from. */
  ask() {
    const get = (title, path, more, wide) => { more.fields = FIELDS; return Home.list(path, more).then(l => ({ title, l, wide })); }, p = this.place;
    const news = (title, type) => get(title, '/Items/Latest', { includeItemTypes: type, limit: 30, groupItems: true });
    const on = type => get('Continue', '/UserItems/Resume', { includeItemTypes: type, limit: 20 });
    if (p === 'home') return [on('Movie,Video,Episode'), get('Next episodes', '/Shows/NextUp', { limit: 20, enableResumable: false }), news('New movies', 'Movie'), news('New shows', 'Series'), get('My list', '/Items', { isFavorite: true, includeItemTypes: 'Movie,Video,Series', recursive: true, limit: 30 })];
    if (p === 'films') return [on('Movie,Video'), news('New', 'Movie')];
    return [on('Episode'), get('Next episodes', '/Shows/NextUp', { limit: 20, enableResumable: false }), news('New', 'Series')];
  }
  load() {
    const grid = this.place === 'home' ? null : new Many('/Items', { includeItemTypes: this.place === 'films' ? 'Movie,Video' : 'Series', recursive: true, sortBy: 'SortName' }, i => this.light(i), 250, 282, 6);
    Promise.all(this.ask().concat(grid ? grid.first() : [])).then(all => {
      const lists = all.filter(x => x && x.l && x.l.length), mark = JSON.stringify([lists, grid && [grid.count, grid.got]]);
      this.there();
      if (mark === this.was) return;
      this.was = mark;
      const rows = lists.map(x => new Row({ title: x.title, high: 400, step: 216, fit: 8, count: x.l.length, card: n => poster(x.l[n], 200, i => this.light(i)) }));
      const at = this.rows.at, had = this.rows.row && this.rows.row.at;
      this.rows.set(grid && grid.count ? rows.concat(grid.lines(this.place === 'films' ? 'All movies' : 'All shows')) : rows);
      if (this.rows.rows[at] && had) this.rows.rows[at].at = Math.min(had, this.rows.rows[at].count - 1);
      this.say(this.rows.rows.length ? '' : { home: 'Your movies and shows appear here. Add a folder in Home, on a phone or a computer.', films: 'No movies yet. Add a folder in Home, on a phone or a computer.', shows: 'No shows yet. Add a folder in Home, on a phone or a computer.' }[this.place]);
      if (!this.rows.rows.length) { empty(this.words); Light.set(''); }
      if (this === App.page && !this.rows.rows.length && !Menu.on) Menu.open(); else this.mark();
    }, e => { this.there(); if (e.code !== 401) { this.say('Home does not answer. Is it switched on?'); setTimeout(() => { if (this === App.page) { this.say(''); this.load(); } }, 5000); } });
  }
  light(i) {
    if (this.now === i) return Light.of(i);
    this.now = i;
    put(empty(this.words), tell(i, true));
    Light.of(i);
  }
  again() { this.load(); }
  back() { if (this.rows.at) { this.rows.at = 0; this.mark(); } else super.back(); }
}

/** One list as a grid: My list, or the films of somebody. */
class Grid extends Page {
  constructor(o) {
    super({ place: o.place });
    this.o = o;
    const h = el('h1', 'cut', o.title);
    h.style.cssText = 'position:absolute;left:156px;top:54px;width:1600px;font-size:64px;line-height:76px';
    put(this.e, h);
    this.grid = this.add(new Pane({ left: 130, top: 160, wide: 1790, high: 920 }));
    this.wait(120, 250, 375, 282);
    this.load();
  }
  load() {
    const m = new Many('/Items', this.o.more, i => Light.of(i), 250, 282, 6);
    m.first().then(() => { this.there(); this.grid.set(m.lines('')); this.say(m.count ? '' : this.o.none || 'Nothing here'); if (!m.count) Light.set(''); this.mark(); });
  }
  again() { this.load(); }
}
