'use strict';
// A channel on the whole screen. Home fetches it from its service and gives it in pieces, by a ticket (docs/home.md, "Other screens"), which every TV plays.

class LivePlayer extends Page {
  constructor(list, at) {
    super({ menu: false });
    this.e.className = 'player live';
    this.v = put(empty(App.film), el('video')).lastChild;
    this.list = list; this.n = at;
    const d = (n, sort) => (this[n] = put(this.e, el('div', sort)).lastChild);
    d('shade', 'all off'); d('time', 'clock off'); d('top', 'head off'); d('foot', 'foot off'); d('wheel', 'turn');
    this.played = put(this.foot, put(el('div', 'line'), el('i', 'played'))).lastChild.firstChild;
    this.left = put(this.foot, el('div', 'time')).lastChild; this.bar = put(this.foot, el('div', 'icons')).lastChild; this.more = put(this.foot, put(el('div', 'more'), el('span', '', 'Channels'), icon('down', 28))).lastChild; this.more.onclick = () => this.others();
    this.typed = new Typed(this, n => list.find({ number: n }).then(r => { this.list = r.list; this.go(r.at); }).catch(e => { if (e.code === 404) this.typed.none(n); }));
    const v = this.v, on = (l, f) => l.split(' ').forEach(n => v.addEventListener(n, () => { if (!this.over && this.ticket) f(); }));
    on('waiting', () => this.turn(true));
    on('playing', () => { this.icons(); this.turn(false); this.tries = 0; this.good = Date.now(); });
    on('error ended', () => this.retry());
    this.hidden = () => { if (document.hidden) this.close(); else this.open(); };
    this.bye = () => this.close();
    document.addEventListener('visibilitychange', this.hidden); window.addEventListener('pagehide', this.bye);
    this.beat = setInterval(() => this.tick(), 1000);
    this.go(at);
  }
  get c() { return this.list.got[this.n]; }
  /** Another channel: its name at once, its picture once no more keys come. */
  go(n) {
    const count = this.list.count;
    this.n = (n % count + count) % count; this.tries = 0; this.blind = 0; this.heard = false; this.say('');
    const here = () => { if (!this.over) { this.draw(); this.icons(); } };
    if (!this.list.get(this.n)) this.list.part(Math.floor(this.n / 60)).then(here, () => {}); else here();
    // The ones beside it, for the next key.
    this.list.get((this.n + 1) % count); this.list.get((this.n + count - 1) % count);
    this.close(); this.show(); this.turn(true);
    clearTimeout(this.soon); this.soon = setTimeout(() => this.open(), App.repeat ? 700 : 350);
    const under = App.pages[App.pages.indexOf(this) - 1] || App.page;
    if (under instanceof Live) under.watched = { list: this.list, at: this.n };
  }
  open() {
    const c = this.c, turn = this.turns = (this.turns || 0) + 1;
    if (this.over || document.hidden) return;
    if (!c) { this.soon = setTimeout(() => this.open(), 300); return; }
    const at = c.id.indexOf(':0:'), body = { own: true, who: Home.who, items: [{ sid: c.id.slice(0, at), kind: 0, id: c.id.slice(at + 3) }], profile: Tv.profile(2), mimes: ['application/vnd.apple.mpegurl'], stream: false };
    // A service with one screen gives nothing new before the last one is given back.
    (this.closing || Promise.resolve()).then(() => Home.ask('POST', '/v1/tickets', body, 40000)).then(r => {
      const path = r.items[0].url, id = path.split('/s/')[1].split('/')[0];
      if (this.over || turn !== this.turns) return LivePlayer.over(id);
      this.ticket = id; this.good = Date.now();
      this.v.src = path;
      const p = this.v.play(); if (p && p.catch) p.catch(() => {});
    }).catch(e => {
      if (this.over || turn !== this.turns || e.code === 401) return;
      if (e.why === 'time') return Time.over();
      if (e.code === 403) return this.say(e.why === 'limit' ? 'This channel is not for you' : 'Live TV does not play away from home by this address');
      if (e.code === 503 && e.why === 'ffmpeg') return this.say('Home cannot give channels to a TV yet. Its converter is missing.');
      this.retry();
    });
  }
  static over(id) { return Home.ask('DELETE', '/v1/tickets/' + id).catch(() => {}); }
  close() {
    this.turns = (this.turns || 0) + 1;
    clearTimeout(this.soon);
    if (!this.ticket) return;
    const id = this.ticket;
    this.ticket = '';
    this.v.removeAttribute('src'); this.v.load();
    this.closing = LivePlayer.over(id);
    this.tell({});
  }
  /** Cut off: once more, a little later each time. */
  retry() {
    if (this.over) return;
    this.close(); this.turn(true);
    if (++this.tries > 4) return this.say('This channel does not answer now');
    this.soon = setTimeout(() => this.open(), 500 * Math.pow(2, this.tries));
  }
  say(words) {
    if (words) this.turn(false);
    if (this.said) { this.e.removeChild(this.said); this.said = null; }
    if (words) this.said = put(this.e, el('p', 'oops', words)).lastChild;
  }
  turn(on) { clearTimeout(this.slow); if (on) this.slow = setTimeout(() => { this.wheel.style.display = ''; }, 400); else this.wheel.style.display = 'none'; }
  /** For who looks after Home. */
  tell(body) { Home.ask('POST', '/v1/playing', body).catch(() => {}); }
  tick() {
    if (this.over || !this.ticket) return;
    const v = this.v, c = this.c;
    if (v.readyState > 2) this.good = Date.now();
    else if (Date.now() - this.good > 25000) return this.retry();
    if (v.currentTime > 5 && !v.videoWidth) { if (++this.blind === 4) this.say('This TV cannot show the picture of this channel'); }
    if (v.currentTime > 8 && !this.heard) { this.heard = true; this.beats = 0; Channels.say('last', { id: c.id }).catch(() => {}); }
    if (this.heard && this.beats++ % 30 === 0) this.tell({ name: c.name, sub: c.now ? c.now.name : '', live: true, at: 0, length: 0, paused: false, way: 'direct', who: Home.who });
    this.list.fresh(this.n);
    if (this.shown) this.draw();
  }
  end() {
    this.close(); this.over = true;
    clearInterval(this.beat); clearTimeout(this.rest); clearTimeout(this.soon); clearTimeout(this.slow); this.typed.end();
    document.removeEventListener('visibilitychange', this.hidden); window.removeEventListener('pagehide', this.bye);
    empty(App.film);
  }

  // ---- what is shown

  draw() {
    const c = this.c, p = c && c.now, off = (e, yes) => e.classList.toggle('off', yes);
    [this.shade, this.time, this.top, this.foot].forEach(e => off(e, !this.shown));
    if (!c || !this.shown) return;
    put(empty(this.time), el('b', '', Programme.time(Date.now())), p ? el('span', '', 'Ends ' + Programme.time(p.stop)) : null);
    const mark = c.id + (p ? p.start : '');
    if (mark !== this.drawn) {
      this.drawn = mark;
      put(empty(this.top), el('h1', 'cut', p ? p.name : c.name), el('p', 'facts', [(c.number > 0 ? c.number + '  ' : '') + c.name].concat(p ? [Programme.time(p.start) + ' to ' + Programme.time(p.stop)] : []).join(', ')));
      put(empty(this.left), el('i', 'now', 'LIVE'), c.next ? el('span', '', 'Next, ' + Programme.time(c.next.start) + ': ') : null, c.next ? el('b', '', c.next.name) : null);
    }
    this.played.style.width = Programme.part(p) * 100 + '%';
  }
  icons() {
    const c = this.c, l = [];
    if (!c) return;
    const add = Bar.add(this, l), paused = this.v.paused && !!this.ticket, p = c.now;
    add('left', null, 'About', () => App.show(new Panel(p ? p.name : c.name, [
      { name: c.heart ? 'Favourite' : 'Add to favourites', picked: c.heart, ok: () => { c.heart = !c.heart; Channels.say('heart', { id: c.id, on: c.heart }).catch(() => { c.heart = !c.heart; }); } },
      { name: 'Channels', ok: () => this.others() }], p && p.about || c.name))).classList.add('wide');
    add('middle', 'previous', 'Previous channel', () => this.go(this.n - 1));
    add('middle', paused ? 'play' : 'pause', paused ? 'Play' : 'Pause', () => this.toggle()).classList.add('main');
    add('middle', 'next', 'Next channel', () => this.go(this.n + 1));
    this.tools = l; if (this.at == null || this.at >= l.length) this.at = Bar.play(l);
    Bar.fill(this.bar, l);
    this.mark();
  }
  /** A channel goes on where it is now after a pause, so it is fetched anew. */
  toggle() { if (!this.ticket) { this.turn(true); return this.open(); } if (this.v.paused) { this.close(); this.turn(true); this.open(); } else this.v.pause(); this.icons(); }
  mark() { if (App.page === this && !App.panel) App.mark(this.shown && this.tools ? this.tools[this.at].e : null); }
  show() {
    this.shown = true; this.draw(); this.mark();
    clearTimeout(this.rest); this.rest = setTimeout(() => { if (!App.panel) this.hide(); }, 5000);
  }
  hide() { this.shown = false; this.draw(); this.mark(); }
  stir() { if (App.pointer) this.show(); }
  /** The channels around this one. */
  others() {
    const l = [];
    for (let n = Math.max(0, this.n - 60); n < Math.min(this.list.count, this.n + 60); n++) { const c = this.list.got[n]; if (c) l.push({ name: (c.number > 0 ? c.number + '  ' : '') + c.name, picked: n === this.n, ok: () => { if (n !== this.n) this.go(n); } }); }
    App.show(new Panel('Channels', l));
  }

  key(k) {
    if (this.typed.key(k)) return;
    if (k === 'next') return this.go(this.n + 1);
    if (k === 'previous') return this.go(this.n - 1);
    if (k === 'stop') return this.back();
    if (k === 'back') return this.shown && !this.said ? this.hide() : this.back();
    if (k === 'toggle' || k === 'pause' && !this.v.paused || k === 'play' && this.v.paused) { this.toggle(); return this.show(); }
    if (k === 'up' || k === 'down' && this.shown) { this.show(); return this.others(); }
    if (!this.shown) { this.at = Bar.play(this.tools || []); return this.show(); }
    if (k === 'left') this.at = Math.max(0, this.at - 1);
    if (k === 'right') this.at = Math.min(this.tools.length - 1, this.at + 1);
    if (k === 'ok' && this.tools) { this.show(); return this.tools[this.at].ok(); }
    this.show();
  }
}
