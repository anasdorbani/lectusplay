'use strict';
// Playing, with the TV's own player. Home says how: the file as it is, or changed into what this TV plays (tv.js).

class Player extends Page {
  constructor(i, at) {
    super({ menu: false });
    this.e.className = 'player';
    this.v = put(empty(App.film), el('video')).lastChild;
    this.build(); this.listen();
    this.begin(i, at);
    this.beat = setInterval(() => this.tick(), 250);
  }

  // ---- what is played

  begin(i, at) {
    this.i = i; this.from = at; this.step = 0; this.how = {}; this.src = null; this.segments = []; this.no = {}; this.to = null; this.saved = -1; this.count = 0; this.blind = 0; this.stalls = new Stalls();
    this.words.load(''); this.head(); this.turn(true);
    const mine = this.mine = {}, ok = () => this.mine === mine && !this.over;
    Home.media('/Items/' + i.Id).then(full => {
      if (!ok()) return;
      this.i = full; this.head();
      if (this.from == null) this.from = Title.seen(full) ? 0 : Title.reached(full);
      this.open();
      Home.list('/MediaSegments/' + i.Id).then(l => { if (ok()) this.segments = l.map(s => ({ sort: s.Type, from: s.StartTicks / TICKS, to: s.EndTicks / TICKS })); }, () => {});
      if (full.Type !== 'Episode') { this.near = {}; return; }
      Home.list('/Shows/' + full.SeriesId + '/Episodes', {}).then(l => { const n = l.findIndex(e => e.Id === full.Id); if (ok()) { this.near = { all: l, previous: l[n - 1], next: l[n + 1] }; this.icons(); } }, () => {});
    }, e => { if (ok() && e.code !== 401) this.oops(e.code === 404 ? 'This is no longer here.' : 'Home does not answer. Is it switched on?'); });
  }
  streams(sort) { return this.src ? this.src.MediaStreams.filter(s => s.Type === sort) : []; }
  /** Asks Home how to play it, from where it is now. */
  open() {
    const h = this.how, mine = this.mine, n = this.opens = (this.opens || 0) + 1;
    this.close(); this.turn(true);
    const body = { UserId: Home.who, DeviceProfile: Tv.profile(this.step, Quality.least(Quality.chosen(), this.room)), StartTimeTicks: Math.round((this.from || 0) * TICKS), EnableDirectPlay: !this.step, EnableDirectStream: !this.step };
    if (h.source) body.MediaSourceId = h.source;
    if (h.sound != null) body.AudioStreamIndex = h.sound;
    if (h.burn != null) body.SubtitleStreamIndex = h.burn;
    Home.media('/Items/' + this.i.Id + '/PlaybackInfo', {}, 'POST', body).then(r => {
      if (this.over || mine !== this.mine || n !== this.opens) return;
      const s = this.src = r.MediaSources[0];
      if (h.sound == null && this.wish()) return this.open();
      this.session = r.PlaySessionId; this.direct = s.SupportsDirectPlay;
      if (!s.SupportsDirectPlay && !s.TranscodingUrl) return this.oops(Quality.never(s));
      this.long = (s.RunTimeTicks || this.i.RunTimeTicks || 0) / TICKS;
      this.v.src = s.SupportsDirectPlay ? Home.file('/Videos/' + this.i.Id + '/stream', { static: true, mediaSourceId: s.Id }) : Home.own(s.TranscodingUrl);
      this.goTo = this.from || 0; this.stalls = new Stalls(); this.stalls.rest(this.direct ? 12000 : 20000);
      this.run(); this.icons();
      if (h.words == null) this.first();
      this.said('');
    }, e => { if (e.why === 'time') return Time.over(); if (!this.over && n === this.opens && e.code !== 401) this.oops('Home does not answer. Is it switched on?'); });
  }
  /** The language somebody chose last time, when this movie has it and does not begin with it. True when Home has to be asked again for it. */
  wish() {
    const l = this.streams('Audio'), want = Kept.get('sound'), now = l.filter(s => s.Index === this.src.DefaultAudioStreamIndex)[0];
    const s = want && now && language(now.Language) !== want && l.filter(x => language(x.Language) === want)[0];
    this.how.sound = s ? s.Index : now ? now.Index : null;
    return !!s;
  }
  /** Subtitles at the start: of the language chosen last time, or those that belong to the movie in any case. */
  first() {
    const want = Kept.get('subs'), l = this.streams('Subtitle').filter(s => s.IsTextSubtitleStream);
    const s = want && l.filter(x => language(x.Language) === want && !x.IsForced)[0] || l.filter(x => x.IsForced)[0];
    this.how.words = s ? s.Index : -1;
    if (s) this.words.load(this.vtt(s));
  }
  vtt(s) { return Home.file('/Videos/' + this.i.Id + '/' + this.src.Id + '/Subtitles/' + s.Index + '/0/Stream.vtt'); }
  run() { const p = this.v.play(); if (p && p.catch) p.catch(() => {}); }
  /** Home may stop changing it; what plays now is over. */
  close() {
    if (!this.session) return;
    this.said('/Stopped'); this.session = '';
    this.v.removeAttribute('src'); this.v.load();
  }
  said(what) {
    if (!this.session) return;
    Home.media('/Sessions/Playing' + what, {}, 'POST', { ItemId: this.i.Id, MediaSourceId: this.src.Id, PlaySessionId: this.session, PositionTicks: Math.round(this.now() * TICKS), IsPaused: this.v.paused, PlayMethod: this.direct ? 'DirectPlay' : 'Transcode' }).catch(() => {});
  }
  /** Where it is, for Continue on every device. */
  save() {
    const at = this.now();
    if (!this.src || this.i.Type === 'Trailer' || this.goTo != null || Math.abs(at - this.saved) < 1) return Promise.resolve();
    this.saved = at;
    const body = { PlaybackPositionTicks: Math.round(at * TICKS) };
    const keep = App.kept = Home.media('/UserItems/' + this.i.Id + '/UserData', {}, 'POST', body).catch(() => {});
    return keep;
  }
  now() { return this.goTo != null ? this.goTo : this.v.currentTime || 0; }
  listen() {
    const v = this.v, on = (l, f) => l.split(' ').forEach(n => v.addEventListener(n, () => { if (!this.over && this.session) f(); }));
    on('loadedmetadata', () => { if (!this.long && isFinite(v.duration)) this.long = v.duration; if (this.goTo > 1) v.currentTime = this.goTo; this.goTo = null; });
    on('waiting seeking', () => this.turn(true));
    on('playing seeked canplay', () => this.turn(false));
    on('play pause', () => { this.icons(); this.show(); this.said('/Progress'); if (v.paused) this.save(); });
    on('ended', () => { const kept = this.save(); if (this.near && this.near.next) this.go(this.near.next); else kept.then(() => this.back(true)); });
    on('error', () => this.less());
    // Another app came in front, or the TV goes off.
    this.hidden = () => { if (document.hidden) { v.pause(); this.save(); } };
    this.bye = () => { if (navigator.sendBeacon && this.src) navigator.sendBeacon(Home.file('/UserItems/' + this.i.Id + '/UserData'), JSON.stringify({ PlaybackPositionTicks: Math.round(this.now() * TICKS) })); };
    document.addEventListener('visibilitychange', this.hidden); window.addEventListener('pagehide', this.bye);
  }
  /** The same from here, with what was chosen now. */
  again() { this.from = this.now(); this.how.source = this.src.Id; this.open(); }
  /** The line is too slow for it: a smaller picture, when Home still answers. */
  smaller() {
    const now = Quality.least(Quality.chosen(), this.room), q = Quality.lower(this.src, this.step > 1 ? Quality.least(now, [1080, 12e6]) : now), n = this.opens;
    this.stalls = new Stalls(); this.stalls.rest(q ? 10000 : 60000);
    // Nothing came yet, and there is nothing smaller: Home may be busy with others. It says so, and the movie begins once it can.
    if (!q) { if (this.goTo != null) Quality.why(this).then(words => { if (words !== Quality.GENERAL && this.goTo != null && !this.over && !this.failed && n === this.opens) note('film', words); }); return; }
    const same = () => !this.over && !this.failed && n === this.opens && !this.v.paused;
    Home.ask('GET', '/v1/hello', null, 8000).then(() => {
      // The line may only have been gone, and is back: then the movie comes faster than it plays, and goes on by itself.
      const had = this.ahead();
      setTimeout(() => {
        if (!same() || this.ahead() - had > 4) return;
        this.room = q; this.again(); note('film', 'Smaller picture, the connection is slow');
      }, 4000);
    }, () => {});
  }
  /** How far the movie is there from where it plays, in its own time. */
  ahead() {
    const b = this.v.buffered, at = this.v.currentTime;
    for (let i = 0; i < b.length; i++) if (b.start(i) <= at + 1 && b.end(i) >= at) return b.end(i);
    return at;
  }
  /** What it got it cannot play: Home changes it, first a little, then into what every TV plays. */
  less() {
    this.from = this.now(); this.blind = 0;
    if (++this.step < 3) return this.open();
    const n = this.opens; this.stalls.rest(60000); this.turn(true);
    Quality.why(this).then(words => { if (!this.over && n === this.opens) this.oops(words); });
  }
  end() {
    this.save(); this.close();
    this.over = true;
    clearInterval(this.beat); clearTimeout(this.rest);
    document.removeEventListener('visibilitychange', this.hidden); window.removeEventListener('pagehide', this.bye);
    empty(App.film);
  }
  back(now) { if (this.out) return; this.out = true; const go = () => App.back(); if (now || !this.src) return go(); this.save().then(go); }
  oops(words) { this.turn(false); this.close(); this.failed = true; put(this.e, el('p', 'oops', words)); this.show(); }

  // ---- what is shown

  build() {
    const d = (n, sort) => (this[n] = put(this.e, el('div', sort)).lastChild);
    d('shade', 'all off'); d('subs', 'subs'); d('time', 'clock off'); d('top', 'head off'); d('foot', 'foot off'); d('ask', 'ask'); d('wheel', 'turn'); d('peek', 'peek');
    this.line = put(this.foot, el('div', 'line')).lastChild;
    this.line.onclick = e => { const b = this.line.getBoundingClientRect(); this.seek((e.clientX - b.left) / b.width * this.long); };
    this.loaded = put(this.line, el('i')).lastChild; this.played = put(this.line, el('i', 'played')).lastChild; this.knob = put(this.line, el('div', 'knob')).lastChild;
    this.left = put(this.foot, el('div', 'time')).lastChild; this.bar = put(this.foot, el('div', 'icons')).lastChild; this.more = put(this.foot, el('div', 'more')).lastChild;
    this.ask.style.display = this.peek.style.display = 'none';
    this.ask.onclick = () => { if (this.offer) this.offer.ok(); };
    this.words = new Words(this.subs); this.at = -1; this.tools = [];
    this.icons();
  }
  /** The name at the top left; the story is behind About. */
  head() {
    const i = this.i;
    put(empty(this.top), el('h1', 'cut', Title.name(i)), Title.facts(i));
  }
  /** As on every large screen: what it is at the left, before, play and next in the middle, how it plays at the right. */
  icons() {
    const l = [], n = this.near || {}, i = this.i, paused = this.v.paused, add = Bar.add(this, l);
    if (i) add('left', null, 'About', () => this.about()).classList.add('wide');
    if (n.previous) add('middle', 'previous', 'Previous episode', () => this.go(n.previous)); else if (!n.next) add('middle', 'back10', 'Back 10 seconds', () => this.jump(-10));
    add('middle', paused ? 'play' : 'pause', paused ? 'Play' : 'Pause', () => this.toggle()).classList.add('main');
    if (n.next) add('middle', 'next', 'Next episode', () => this.go(n.next)); else if (!n.previous) add('middle', 'forward10', 'Forward 10 seconds', () => this.jump(10));
    if ((i && i.MediaSources || []).length > 1) add('right', 'version', 'Versions', () => this.versions());
    if (this.streams('Audio').length > 1) add('right', 'sound', 'Audio', () => this.sounds());
    if (this.streams('Subtitle').length) add('right', 'subs', 'Subtitles', () => this.subtitles());
    if (this.src && Quality.below(this.src).length) add('right', 'film', 'Quality', () => Quality.panel(this));
    const was = this.tools && this.tools[this.at] && this.tools[this.at].name, play = x => x === 'play' || x === 'pause';
    this.tools = l; this.at = l.findIndex(t => t.name === was || play(was) && play(t.name));
    Bar.fill(this.bar, l);
    empty(this.more); if (n.all && n.all.length > 1) put(this.more, el('span', '', 'Episodes'), icon('down', 28));
    this.more.onclick = () => this.episodes();
    this.mark();
  }
  about() { const i = this.i; App.show(new Panel(Title.name(i), [{ name: 'Go on watching', ok: () => {} }], i.Overview || '')); }
  episodes() { const n = this.near || {}; if (n.all && n.all.length > 1) App.show(new Panel('Episodes', n.all.map(e => ({ name: Title.number(e) + '  ' + e.Name, picked: e.Id === this.i.Id, ok: () => this.go(e) })))); }
  mark() { if (App.page === this && !App.panel) App.mark(!this.shown ? null : this.at < 0 ? this.line : this.tools[this.at].e); }
  turn(on) { clearTimeout(this.slow); if (on) this.slow = setTimeout(() => { this.wheel.style.display = ''; }, 400); else this.wheel.style.display = 'none'; if (on && !this.src) this.wheel.style.display = 'none'; }
  show() {
    this.shown = true; this.draw(); this.mark();
    clearTimeout(this.rest);
    this.rest = setTimeout(() => { if (!this.v.paused && !App.panel && this.to == null) this.hide(); }, 4000);
  }
  hide() { this.shown = false; this.at = -1; this.draw(); this.mark(); }
  stir() { if (App.pointer) this.show(); }
  draw() {
    const off = (e, yes) => e.classList.toggle('off', yes), long = this.long || 0, at = this.to != null ? this.to : this.now(), part = x => long ? Math.min(100, x / long * 100) + '%' : '0';
    [this.shade, this.time, this.top, this.foot].forEach(e => off(e, !this.shown));
    this.subs.className = 'subs' + (this.shown ? ' high' : '');
    if (!this.shown) return;
    const d = new Date(), end = new Date(Date.now() + (long - at) * 1000), t = x => x.getHours() + ':' + two(x.getMinutes());
    put(empty(this.time), el('b', '', t(d)), long ? el('span', '', 'Ends ' + t(end)) : null);
    put(empty(this.left), el('b', '', clock(at)), document.createTextNode(' / ' + clock(long)));
    const b = this.v.buffered, a = this.v.currentTime;
    let to = 0;
    for (let n = 0; n < b.length; n++) if (b.start(n) <= a + 1 && b.end(n) > to) to = b.end(n);
    this.loaded.style.width = part(to); this.played.style.width = part(at); this.knob.style.left = part(at);
    this.small(at);
  }
  /** The picture of the place that is looked for. */
  small(at) {
    const all = this.to != null && this.src && this.i.Trickplay && this.i.Trickplay[this.src.Id], t = all && all[Object.keys(all)[0]];
    this.peek.style.display = t ? '' : 'none';
    // The two would lie over each other.
    this.top.classList.toggle('off', !!t);
    if (!t) return;
    const n = Math.min(t.ThumbnailCount - 1, Math.floor(at * 1000 / t.Interval)), each = t.TileWidth * t.TileHeight, k = n % each;
    if (!this.peek.firstChild) put(this.peek, el('div'), el('span'));
    const p = this.peek.firstChild, high = Math.round(320 * t.Height / t.Width);
    p.style.height = high + 'px';
    p.style.backgroundImage = 'url("' + Home.file('/Videos/' + this.i.Id + '/Trickplay/' + t.Width + '/' + Math.floor(n / each) + '.jpg', { MediaSourceId: this.src.Id }) + '")';
    p.style.backgroundSize = 320 * t.TileWidth + 'px auto';
    p.style.backgroundPosition = -320 * (k % t.TileWidth) + 'px ' + -high * Math.floor(k / t.TileWidth) + 'px';
    this.peek.lastChild.textContent = clock(at);
    this.peek.style.left = Math.max(237, Math.min(1683, 77 + 1766 * at / this.long)) + 'px';
  }
  tick() {
    if (this.over || !this.src || this.failed) return;
    const at = this.now();
    this.words.show(at);
    if (this.shown) this.draw();
    // A picture it does not know is no error for a browser: it plays the sound alone. What comes last is believed, should a TV never tell the size.
    if (!this.v.paused && this.goTo == null && this.step < 2 && this.v.readyState > 2 && !this.v.videoWidth && this.streams('Video').length) { if (++this.blind > 6) return this.less(); } else this.blind = 0;
    if (!this.v.paused && ++this.count % 40 === 0) { this.save(); this.said('/Progress'); }
    this.propose(at);
    if (this.stalls.look(!this.v.paused && this.to == null && (this.goTo != null || this.v.readyState < 3 && !this.v.ended))) this.smaller();
  }

  // ---- skipping, and the next episode

  propose(at) {
    const next = this.near && this.near.next, long = this.long, NAMES = { Intro: 'Skip intro', Recap: 'Skip recap', Commercial: 'Skip ad' };
    const s = this.segments.filter(x => at >= x.from && at < x.to - 2)[0], outro = this.segments.filter(x => x.sort === 'Outro')[0];
    let o = null;
    if (s && NAMES[s.sort]) o = { key: s.sort + s.from, name: NAMES[s.sort], ok: () => { this.no[s.sort + s.from] = 1; this.seek(s.to); } };
    else if (next && long && this.goTo == null && (outro ? at >= outro.from : long > 120 && long - at < 20)) o = { key: 'next', name: 'Next episode', wait: 10, ok: () => this.go(next) };
    if (o && (this.no[o.key] || this.shown || this.to != null)) o = null;
    if ((o && o.key) !== (this.offer && this.offer.key)) {
      this.offer = o; this.since = 0;
      this.ask.style.display = o ? '' : 'none'; empty(this.ask);
      if (o) put(this.ask, el('i'), el('span', '', o.name));
    }
    if (!this.offer || !this.offer.wait || this.v.paused) return;
    this.since += 0.25;
    this.ask.firstChild.style.width = Math.min(100, this.since / this.offer.wait * 100) + '%';
    if (this.since >= this.offer.wait) this.offer.ok();
  }
  go(i) { this.save(); this.close(); this.offer = null; this.ask.style.display = 'none'; this.near = {}; this.hide(); this.begin(i); }

  // ---- choosing

  versions() {
    App.show(new Panel('Versions', this.i.MediaSources.map(s => ({ name: s.Name, picked: s.Id === this.src.Id, ok: () => { this.from = this.now(); this.step = 0; this.how = { source: s.Id }; this.words.load(''); this.open(); } }))));
  }
  sounds() {
    App.show(new Panel('Audio', this.streams('Audio').map((s, n) => ({ name: track(s, n), picked: s.Index === this.how.sound, ok: () => {
      if (s.Index === this.how.sound) return;
      Kept.set('sound', language(s.Language)); this.from = this.now(); this.how.sound = s.Index; this.how.source = this.src.Id; this.open();
    } }))));
  }
  subtitles() {
    const pick = s => {
      const burned = this.how.burn != null, image = s && !s.IsTextSubtitleStream;
      this.how.words = s ? s.Index : -1; this.how.burn = image ? s.Index : null;
      Kept.set('subs', s ? language(s.Language) : '');
      this.words.load(s && !image ? this.vtt(s) : '');
      // Pictures of words have to be painted into the film by Home.
      if (burned || image) { this.from = this.now(); this.how.source = this.src.Id; this.open(); }
    };
    App.show(new Panel('Subtitles', [{ name: 'Off', picked: this.how.words === -1, ok: () => pick(null) }].concat(this.streams('Subtitle').map((s, n) => ({ name: track(s, n), picked: s.Index === this.how.words, ok: () => pick(s) })))));
  }

  // ---- keys

  toggle() { if (this.to != null) return this.land(); if (this.v.paused) this.run(); else this.v.pause(); }
  /** Goes there once no more keys come. */
  seek(to) {
    if (!this.src || this.failed) return;
    this.to = Math.max(0, Math.min((this.long || 1e9) - 2, to));
    this.show();
    clearTimeout(this.soon);
    this.soon = setTimeout(() => this.land(), 600);
  }
  land() { clearTimeout(this.soon); if (this.to == null) return; const t = this.to; this.to = null; if (this.goTo != null) this.goTo = t; else { this.stalls.rest(4000); this.v.currentTime = t; } this.show(); }
  /** Held down, it goes faster and faster. */
  jump(by) { this.held = App.repeat ? (this.held || 0) + 1 : 0; this.seek((this.to != null ? this.to : this.now()) + by * Math.min(12, 1 + Math.floor(this.held / 6))); }
  key(k) {
    if (this.failed) { if (k === 'back' || k === 'ok' || k === 'stop') this.back(true); return; }
    if (k === 'stop') return this.back();
    if (k === 'toggle') return this.toggle();
    if (k === 'play') return this.run();
    if (k === 'pause') return this.v.pause();
    if (k === 'rewind' || k === 'forward') return this.jump(k === 'rewind' ? -30 : 30);
    if (k === 'next' || k === 'previous') { if (this.near && this.near[k]) this.go(this.near[k]); return; }
    if (!this.shown) {
      if (this.offer && k === 'ok') return this.offer.ok();
      if (this.offer && k === 'back') { this.no[this.offer.key] = 1; return; }
      if (k === 'back') return this.back();
      if (k === 'ok') { this.at = Bar.play(this.tools); this.toggle(); return this.show(); }
      if (k === 'left' || k === 'right') return this.jump(k === 'left' ? -10 : 10);
      if (k === 'down') this.at = Bar.play(this.tools);
      return this.show();
    }
    if (k === 'back') { if (this.to != null) { clearTimeout(this.soon); this.to = null; return this.show(); } if (this.v.paused) return this.back(); return this.hide(); }
    if (this.at < 0) {
      if (k === 'left' || k === 'right') return this.jump(k === 'left' ? -10 : 10);
      if (k === 'ok') return this.toggle();
      if (k === 'down') this.at = Bar.play(this.tools);
    } else {
      if (k === 'left') this.at = Math.max(0, this.at - 1);
      if (k === 'right') this.at = Math.min(this.tools.length - 1, this.at + 1);
      if (k === 'up') this.at = -1;
      if (k === 'down') { this.show(); return this.episodes(); }
      if (k === 'ok') { this.show(); return this.tools[this.at].ok(); }
    }
    this.show();
  }
}
