'use strict';
// Music: what is new, who plays, an album, and the song that goes on while somebody looks around.

const COVER = { wide: 230, step: 262, fit: 6 };
/** The cover of an album, the face of an artist, or for a song that of its album. */
function cover(i, wide) {
  const t = i.ImageTags && i.ImageTags.Primary;
  if (i.Type === 'Audio' && i.AlbumId && i.AlbumPrimaryImageTag) return Home.picture(i.AlbumId, 'Primary', i.AlbumPrimaryImageTag, wide);
  return t ? Home.picture(i.Id, 'Primary', t, wide) : '';
}
function by(i) { return i.Type === 'Audio' ? (i.Artists || []).join(', ') || i.AlbumArtist || '' : i.AlbumArtist || (i.Artists || []).join(', '); }
function record(i, on) {
  return { e: card({ wide: COVER.wide, high: COVER.wide, src: cover(i, 300), name: i.Name, below: true, under: by(i) }), light: () => on && on(i), ok: () => App.open(new AlbumPage(i)), play: () => songs(i).then(l => Music.play(l)) };
}
function artist(i) { return { e: card({ wide: 190, high: 170, face: true, src: cover(i, 200), name: i.Name, below: true }), light: () => Light.set(''), ok: () => App.open(new ArtistPage(i)) }; }
function songs(i) { return Home.list('/Items', { parentId: i.Id, sortBy: 'ParentIndexNumber,IndexNumber' }); }

/** What plays, and what comes after it. One <audio> for all of it: some of these TVs have only one. */
const Music = {
  l: [], at: 0, album: false, a: null, bad: 0,
  get now() { return Music.l[Music.at]; },
  get on() { return !!Music.a && !Music.a.paused; },
  play(l, at) {
    if (!l.length) return;
    // One album in its order has the loudness of the album, so that its quiet songs stay quiet.
    Music.l = l; Music.bad = 0; Music.album = l.every(i => i.AlbumId && i.AlbumId === l[0].AlbumId);
    Music.go(at || 0); App.open(new Playing());
  },
  mix(l) { l = l.slice(); for (let n = l.length - 1; n > 0; n--) { const k = Math.floor(Math.random() * (n + 1)), x = l[n]; l[n] = l[k]; l[k] = x; } Music.play(l); Music.album = false; Music.loud(); },
  go(n) {
    const a = Music.a || Music.build();
    if (!Music.l[n]) return Music.stop();
    Music.at = n; Music.said = '';
    a.src = Home.base + '/media' + Music.way(Music.now) + '&ApiKey=' + Home.token;
    Music.loud(); Music.start();
    Menu.has('playing', true); Music.tell();
  },
  /** Home gives the file when this TV plays its kind, and otherwise makes one that every TV plays. */
  way(i) { return '/Audio/' + i.Id + '/universal' + Home.query({ container: Music.kinds, audioCodec: 'aac' }); },
  loud() { const i = Music.now, g = (Music.album ? i.AlbumNormalizationGain : null) || i.NormalizationGain || 0; Music.a.volume = Math.min(1, Math.pow(10, g / 20)); },
  start() { const p = Music.a.play(); if (p && p.catch) p.catch(() => {}); },
  toggle() { if (Music.on) Music.a.pause(); else Music.start(); },
  to(s) { const a = Music.a; if (a.duration) a.currentTime = Math.max(0, Math.min(a.duration - 1, s)); },
  /** Its beginning first, as everywhere. */
  before() { if (Music.a.currentTime > 4 || !Music.at) Music.to(0); else Music.go(Music.at - 1); },
  stop() {
    if (!Music.l.length) return;
    Music.l = []; Music.at = 0; Music.a.removeAttribute('src'); Music.a.load();
    Menu.has('playing', false); Music.tell();
  },
  tell() { const p = App.page; if (p && p.song) p.song(); },
  build() {
    const a = Music.a = el('audio'), can = t => !!a.canPlayType(t);
    Music.kinds = [['mp3', 'audio/mpeg'], ['m4a|aac', 'audio/mp4; codecs="mp4a.40.2"'], ['flac', 'audio/flac'], ['ogg|vorbis', 'audio/ogg; codecs="vorbis"'], ['ogg|opus', 'audio/ogg; codecs="opus"'], ['wav', 'audio/wav']].filter(k => can(k[1])).map(k => k[0]).join() || 'none';
    a.addEventListener('ended', () => { if (Music.now) Music.go(Music.at + 1); });
    a.addEventListener('playing', () => {
      Music.bad = 0; Music.tell();
      // One that Home has to make is ready then when this one ends.
      const n = Music.l[Music.at + 1]; if (n) Home.ask('HEAD', '/media' + Music.way(n), null, 120000).catch(() => {});
    });
    a.addEventListener('pause', Music.tell);
    a.addEventListener('error', () => {
      if (!Music.now || !a.getAttribute('src')) return;
      // It never says why: perhaps the time is over.
      Time.ask(false);
      // One song may be damaged; three in a row are a Home that does not answer.
      if (++Music.bad < 3 && Music.l[Music.at + 1]) return Music.go(Music.at + 1);
      Music.said = 'This cannot be played now'; Music.tell();
    });
    document.addEventListener('visibilitychange', () => { if (document.hidden) a.pause(); });
    window.addEventListener('pagehide', () => a.pause());
    return a;
  },
  /** The keys for playing are for the music, wherever somebody is. */
  key(k) {
    if (!Music.now) return false;
    if (k === 'toggle' || k === 'play' && !Music.on || k === 'pause' && Music.on) Music.toggle();
    else if (k === 'stop') Music.stop();
    else if (k === 'next') Music.go(Music.at + 1);
    else if (k === 'previous') Music.before();
    else if (k === 'rewind' || k === 'forward') Music.to(Music.a.currentTime + (k === 'forward' ? 10 : -10));
    else return k === 'play' || k === 'pause';
    return true;
  }
};

/** Name of a place, as on every page of it. */
function heading(words) { const h = el('h1', 'cut', words); h.style.cssText = 'position:absolute;left:156px;top:54px;width:1600px;font-size:64px;line-height:76px'; return h; }

class MusicPage extends Page {
  constructor() {
    super({ place: 'music' });
    put(this.e, heading('Music'));
    this.rows = this.add(new Pane({ left: 130, top: 160, wide: 1790, high: 920 }));
    this.wait(160, COVER.wide, COVER.wide, COVER.step);
    this.load();
  }
  load() {
    const light = i => Light.of(i), get = (path, more) => Home.list(path, more).catch(() => []);
    const all = new Many('/Items', { includeItemTypes: 'MusicAlbum', recursive: true, sortBy: 'SortName' }, light, COVER.wide, COVER.step, COVER.fit);
    const who = new Many('/Artists/AlbumArtists', { sortBy: 'SortName' }, null, 190, 212, 8);
    all.make = i => record(i, light); all.tall = COVER.wide + 116;
    Promise.all([get('/Items', { includeItemTypes: 'MusicAlbum', recursive: true, isFavorite: true, sortBy: 'SortName', limit: 60 }), get('/Items/Latest', { includeItemTypes: 'MusicAlbum', limit: 30 }), all.first(), who.first()]).then(r => {
      this.there();
      const row = (title, l) => new Row({ title, high: COVER.wide + 164, step: COVER.step, fit: COVER.fit, count: l.length, card: n => record(l[n], light) }), rows = [];
      if (r[0].length) rows.push(row('Favourites', r[0]));
      if (r[1].length) rows.push(row('New', r[1]));
      if (who.count) rows.push(who.row('Artists', 310, artist));
      const at = this.rows.at, had = this.rows.row && this.rows.row.at;
      this.rows.set(rows.concat(all.lines('All albums')));
      if (this.rows.row && had) this.rows.row.at = Math.min(had, this.rows.row.count - 1);
      this.rows.at = Math.min(at, Math.max(0, this.rows.rows.length - 1));
      this.say(this.rows.rows.length ? '' : 'No music yet. Add a folder in Home, on a phone or a computer.');
      this.mark();
    });
  }
  again() { this.load(); }
  back() { if (this.rows.at) { this.rows.at = 0; this.mark(); } else super.back(); }
}

/** An album: its cover on the left, its songs on the right. */
class AlbumPage extends Page {
  constructor(i) {
    super({});
    this.i = i;
    this.told = put(this.e, el('div', 'record')).lastChild;
    this.keys = this.add(new Pane({ left: 130, top: 806, wide: 580, high: 200 })); this.keys.e.style.overflow = 'visible';
    this.list = this.add(new Pane({ left: 690, top: 0, wide: 1230, high: 1080, anchor: 400, end: true }));
    this.head(); this.load();
    Light.set('');
  }
  end() { this.over = true; }
  load() {
    Promise.all([Home.media('/Items/' + this.i.Id), songs(this.i)]).then(r => {
      if (this.over) return;
      this.i = r[0]; this.l = r[1];
      this.head(); this.draw();
    }).catch(e => { if (e.code === 404) { this.list.set([]); this.keys.set([]); this.say('This is no longer here.'); this.said.style.left = '716px'; } });
  }
  head() {
    const i = this.i, l = this.l || [], all = l.reduce((s, x) => s + Title.long(x), 0), u = i.UserData || {};
    const c = card({ wide: 440, high: 440, src: cover(i, 600), name: i.Name }), about = [i.ProductionYear, l.length ? l.length + (l.length === 1 ? ' song' : ' songs') : '', all ? long(all) : ''].filter(x => x).join(', ');
    c.style.position = 'relative';
    put(empty(this.told), c, el('h1', 'two', i.Name), by(i) ? el('p', 'semi cut', by(i)) : null, el('p', 'soft', about));
    if (!l.length) return;
    const flow = [button('play', 'Play', () => Music.play(this.l), true), round('shuffle', 'Mixed', () => Music.mix(this.l)), round(u.IsFavorite ? 'heart_full' : 'heart', u.IsFavorite ? 'In favourites' : 'Favourite', () => {
      const on = !u.IsFavorite;
      u.IsFavorite = on; this.head(); this.mark();
      Home.media('/UserFavoriteItems/' + i.Id, {}, on ? 'POST' : 'DELETE').catch(() => { u.IsFavorite = !on; this.head(); this.mark(); });
    })], who = (i.AlbumArtists || [])[0];
    if (u.IsFavorite) flow[2].e.classList.add('picked');
    if (who && who.Id) flow.push(round('person', 'Artist', () => App.open(new ArtistPage({ Id: who.Id, Name: who.Name }))));
    const r = new Row({ high: 180, flow }), had = this.keys.row;
    r.at = had ? had.at : 0; this.keys.set([r]);
  }
  draw() {
    let disc = 0;
    const discs = this.l.some(i => (i.ParentIndexNumber || 1) > 1), rows = [];
    this.l.forEach((i, n) => {
      const d = i.ParentIndexNumber || 1, e = el('div', 'song'), is = Music.now && Music.now.Id === i.Id;
      if (discs && d !== disc) rows.push(new Row({ title: 'Disc ' + (disc = d), high: 58, flow: [], head: el('div') }));
      put(e, put(el('span', 'no'), is ? icon('sound', 28) : document.createTextNode(i.IndexNumber || n + 1)), put(el('div', 'words'), el('div', 'semi cut', i.Name), by(i) && by(i) !== by(this.i) ? el('div', 'under cut', by(i)) : null), el('span', 'soft', Title.long(i) ? clock(Title.long(i)) : ''));
      if (is) e.classList.add('picked');
      rows.push(new Row({ high: 84, flow: [{ e, ok: () => Music.play(this.l, n) }] }));
    });
    // As far from the top as the cover, and the last one from the bottom.
    if (rows.length) { rows.unshift(new Row({ high: 90, flow: [], head: el('div') })); rows.push(new Row({ high: 60, flow: [], head: el('div') })); }
    const at = this.list.at;
    this.list.set(rows);
    if (at && rows[at] && rows[at].count) this.list.at = at;
    this.mark();
  }
  song() { if (this.l) this.draw(); }
  again() { this.load(); }
}

/** Somebody who plays: their albums, and those they only play along in. */
class ArtistPage extends Page {
  constructor(i) {
    super({});
    this.i = i; this.all = this.add(new Pane({ left: 130, top: 0, wide: 1790, high: 1080, anchor: 40 }));
    this.wait(420, COVER.wide, COVER.wide, COVER.step); this.load();
    Light.set('');
  }
  end() { this.over = true; clearTimeout(this.soon); }
  load() {
    const id = this.i.Id, get = more => Home.list('/Items', Object.assign({ includeItemTypes: 'MusicAlbum', recursive: true, sortBy: 'ProductionYear,SortName', sortOrder: 'Descending', limit: 200 }, more)).catch(() => []);
    Promise.all([Home.media('/Items/' + id).catch(() => this.i), get({ albumArtistIds: id }), get({ contributingArtistIds: id })]).then(r => {
      if (this.over) return;
      this.there(); this.i = r[0];
      const i = this.i, f = card({ face: true, wide: 220, high: 220, src: cover(i, 300), name: i.Name }), h = put(el('div', 'who-is'), f, put(el('div'), el('h1', 'cut', i.Name), i.Overview ? el('p', 'about two', i.Overview) : null));
      f.style.position = 'relative'; f.style.flexShrink = 0; h.lastChild.style.cssText = 'margin-left:48px;max-width:1300px';
      h.style.cssText = 'margin-left:26px;height:320px;padding-top:50px';
      const rows = [new Row({ high: 470, head: h, flow: [button('play', 'Play', () => this.songs().then(l => Music.play(l)), true), round('shuffle', 'Mixed', () => this.songs().then(l => Music.mix(l)))] })];
      const row = (title, l) => { for (let a = 0; a < l.length; a += COVER.fit) rows.push(new Row({ title: a ? '' : title, high: COVER.wide + (a ? 116 : 164), grid: true, step: COVER.step, fit: COVER.fit, count: Math.min(COVER.fit, l.length - a), card: n => record(l[a + n]) })); };
      row('Albums', r[1]); row('Also in', r[2]);
      const at = this.all.at, had = this.all.row && this.all.row.at;
      this.all.set(rows); this.all.at = Math.min(at, rows.length - 1);
      if (had) this.all.row.at = Math.min(had, this.all.row.count - 1);
      this.mark();
    });
  }
  songs() { return Home.list('/Items', { includeItemTypes: 'Audio', recursive: true, artistIds: this.i.Id, sortBy: 'ProductionYear,Album,ParentIndexNumber,IndexNumber', limit: 1000 }); }
  again() { this.load(); }
}

/** The song that plays, on the whole screen. Back leaves it on. */
class Playing extends Page {
  constructor() {
    super({ menu: false });
    this.cover = put(this.e, el('div', 'cover-of')).lastChild; this.told = put(this.e, el('div', 'plays')).lastChild;
    this.line = put(this.e, put(el('div', 'player-line'), el('i'))).lastChild; this.time = put(this.e, el('div', 'player-time')).lastChild;
    this.keys = this.add(new Pane({ left: 890, top: 720, wide: 1000, high: 200 })); this.keys.e.style.overflow = 'visible';
    this.beat = setInterval(() => this.tick(), 500);
    this.song();
  }
  end() { clearInterval(this.beat); }
  song() {
    const i = Music.now;
    if (!i) { if (this === App.page) App.back(); return; }
    const next = Music.l[Music.at + 1];
    if (this.id !== i.Id) {
      this.id = i.Id;
      const src = cover(i, 800), was = this.src; this.src = src;
      if (was !== src) { empty(this.cover); put(this.cover, el('div', 'none', i.Album || i.Name), src ? img(src) : null); }
    }
    put(empty(this.told), el('h1', 'two', i.Name), el('p', 'semi cut', by(i)), el('p', 'soft cut', Music.said || [i.Album, i.ProductionYear].filter(x => x).join(', ')));
    const r = new Row({ high: 190, flow: [round('previous', 'Before', () => Music.before()), round(Music.on ? 'pause' : 'play', Music.on ? 'Pause' : 'Play', () => Music.toggle()), round('next', next ? 'Next: ' + next.Name : 'The last one', () => { if (next) Music.go(Music.at + 1); })] });
    r.at = this.keys.row ? this.keys.row.at : 1;
    this.keys.set([r]); this.tick(); this.mark();
  }
  tick() {
    const a = Music.a, i = Music.now;
    if (!i) return;
    const all = Title.long(i) || a.duration || 0;
    this.line.firstChild.style.width = (all ? Math.min(1, a.currentTime / all) * 100 : 0) + '%';
    this.time.textContent = clock(a.currentTime) + ' of ' + clock(all);
  }
  again() { this.song(); }
}
