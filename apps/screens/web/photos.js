'use strict';
// Photos: the folders, one folder, and one photo after the other on the whole screen.

const TILE = { wide: 400, high: 267, step: 424, fit: 4 }, SHOT = { wide: 270, step: 290, fit: 6 };
/** The day a photo was taken, by the clock of the camera. */
function taken(i) { return day(i.LectusTaken || i.PremiereDate); }
function pile(i) { return { e: card({ wide: TILE.wide, high: TILE.high, src: cover(i, 500), name: i.Name, below: true, under: day(i.PremiereDate) }), ok: () => App.open(new PhotoPage(i)) }; }

/** All folders with photos, or what is in one of them. */
class PhotoPage extends Page {
  constructor(i) {
    super({ place: i ? '' : 'photos' });
    this.i = i; put(this.e, heading(i ? i.Name : 'Photos'));
    this.all = this.add(new Pane({ left: 130, top: 160, wide: 1790, high: 920 }));
    this.wait(160, TILE.wide, TILE.high, TILE.step); this.load();
    Light.set('');
  }
  end() { this.over = true; clearTimeout(this.soon); }
  load() {
    const i = this.i, many = (more, wide, step, fit, make, tall) => { const m = new Many('/Items', more, null, wide, step, fit); m.make = make; m.tall = tall; return m; };
    const inside = more => { if (i) more.parentId = i.Id; return more; };
    const piles = many(inside({ includeItemTypes: 'PhotoAlbum', recursive: !i, sortBy: 'PremiereDate,SortName', sortOrder: 'Descending' }), TILE.wide, TILE.step, TILE.fit, pile, TILE.high + 110);
    if (!i) { piles.first().then(() => this.draw(piles.lines(''), 'No photos yet. Add a folder in Home, on a phone or a computer.')); return; }
    const films = many(inside({ includeItemTypes: 'Video' }), TILE.wide, TILE.step, TILE.fit, x => ({ e: card({ wide: TILE.wide, high: TILE.high, src: Title.still(x, 500), name: x.Name, below: true, under: Title.long(x) ? long(Title.long(x)) : '' }), ok: () => App.open(new Player(x)) }), TILE.high + 110);
    const shots = this.shots = many(inside({ includeItemTypes: 'Photo', sortBy: 'PremiereDate,SortName' }), SHOT.wide, SHOT.step, SHOT.fit, null, SHOT.wide + 20);
    shots.make = (x, n) => ({ e: card({ wide: SHOT.wide, high: SHOT.wide, src: cover(x, 300), none: x.Name }), ok: () => App.open(new Shots(this, n)), play: () => App.open(new Shots(this, n, true)) });
    Promise.all([piles.first(), films.first(), shots.first()]).then(() => {
      const more = piles.count || films.count;
      this.lines = shots.lines(more && shots.count ? 'Photos' : '');
      this.draw(piles.lines(films.count || shots.count ? 'Folders' : '').concat(films.lines('Videos'), this.lines), 'Nothing here');
    });
  }
  draw(rows, none) {
    if (this.over) return;
    this.there();
    const at = this.all.at, had = this.all.row && this.all.row.at;
    this.all.set(rows); this.all.at = Math.min(at, Math.max(0, rows.length - 1));
    if (had) this.all.row.at = Math.min(had, this.all.row.count - 1);
    this.say(rows.length ? '' : none); this.mark();
  }
  /** Back at the photo that was on the screen last. */
  reach(n) { const r = this.lines[Math.floor(n / SHOT.fit)]; if (!r) return; this.all.at = this.all.rows.indexOf(r); r.at = n % SHOT.fit; }
  again() { if (!this.i || !this.shown) this.load(); this.shown = false; }
}

/** One photo on the whole screen; left and right go on, Play goes on by itself, OK shows its day. */
class Shots extends Page {
  constructor(page, n, runs) {
    super({ menu: false });
    this.e.className = 'shots'; this.page = page; this.m = page.shots; this.n = n;
    this.foot = put(this.e, el('div', 'day off')).lastChild;
    this.show(); if (runs) this.run(true);
  }
  end() { this.over = true; clearTimeout(this.next); this.page.shown = true; this.page.reach(this.n); }
  src(n) { const i = this.m.got[n]; return i ? cover(i, 1920) : ''; }
  show() {
    const n = this.n, i = this.m.got[n];
    clearTimeout(this.next);
    // The next ones of a long folder may not be asked for yet.
    if (!i) { const t = this.turns = (this.turns || 0) + 1; this.m.part(Math.floor(n / 60)).then(() => { if (!this.over && this.turns === t && this.n === n && this.m.got[n]) this.show(); }); return; }
    const old = this.e.querySelectorAll('img'), p = img(this.src(n));
    this.e.insertBefore(p, this.foot);
    const gone = () => { for (let k = 0; k < old.length; k++) if (old[k].parentNode) this.e.removeChild(old[k]); };
    p.onload = () => {
      if (this.over || this.n !== n) return;
      void p.offsetWidth; p.classList.add('on'); setTimeout(gone, 400);
      // The one after it is fetched while this one is looked at; more would fill the memory of a TV.
      const k = this.src((n + 1) % this.m.count); if (k) new Image().src = k;
      if (this.runs) this.next = setTimeout(() => this.go(1), 7000);
    };
    p.onerror = () => { if (this.over || this.n !== n) return; gone(); if (p.parentNode) this.e.replaceChild(el('p', 'oops', 'There is no picture of this photo'), p); if (this.runs) this.next = setTimeout(() => this.go(1), 3000); };
    const o = this.e.querySelector('.oops'); if (o) this.e.removeChild(o);
    put(empty(this.foot), el('b', '', taken(i) || i.Name), el('span', '', n + 1 + ' of ' + this.m.count));
  }
  go(by) {
    const n = this.n + by;
    if (this.runs) this.n = (n + this.m.count) % this.m.count; else if (n < 0 || n >= this.m.count) return; else this.n = n;
    this.show();
  }
  run(on) { this.runs = on; clearTimeout(this.next); if (on) { this.foot.classList.add('off'); this.next = setTimeout(() => this.go(1), 7000); } else this.foot.classList.remove('off'); }
  mark() { App.mark(null); }
  key(k) {
    if (k === 'back' || k === 'stop') return this.back();
    if (k === 'left' || k === 'previous' || k === 'rewind') this.go(-1);
    else if (k === 'right' || k === 'next' || k === 'forward') this.go(1);
    else if (k === 'play' || k === 'toggle' || k === 'pause') this.run(k === 'toggle' ? !this.runs : k === 'play');
    else if (k === 'ok') { if (this.runs) this.run(false); else this.foot.classList.toggle('off'); }
  }
}
