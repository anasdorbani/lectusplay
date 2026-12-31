'use strict';
// Live TV: the groups, their channels with what is on now, and the programmes of one channel, from left to right.

/** The channels of a group, asked for in parts when they come near. Home has put them together: names, order and what is hidden are as this person has them. */
class Channels {
  constructor(group) { this.group = group; this.got = {}; this.asked = {}; this.count = 0; }
  static ask(path, more) { return Home.ask('GET', '/v1/live' + path + Home.query(more), null, 120000); }
  static say(what, body) { return Home.ask('POST', '/v1/live/' + what + Home.query(), body); }
  put(r) { r.channels.forEach((c, n) => { this.got[r.from + n] = c; }); this.count = r.count; if (this.came) this.came(r.from, r.channels.length); return r; }
  part(n) {
    if (this.asked[n]) return this.asked[n];
    return this.asked[n] = Channels.ask('/channels', { group: this.group, from: n * 60, most: 60 }).then(r => this.put(r), e => { delete this.asked[n]; throw e; });
  }
  get(n) {
    if (!this.got[n]) this.part(Math.floor(n / 60)).catch(() => {});
    return this.got[n];
  }
  /** The place of a channel, by its id (`at`) or its `number`: in this group, or else in the list of all, which comes with the answer. */
  find(what) {
    what.group = this.group; what.most = 60;
    return Channels.ask('/channels', what).then(r => {
      const l = r.group === this.group ? this : new Channels(r.group);
      l.asked[r.from / 60] = Promise.resolve(r); l.put(r);
      return { list: l, at: r.at };
    });
  }
  /** What was on is over, or the guide was not there yet: the same part once more. */
  fresh(n) { const p = Math.floor(n / 60), c = this.got[n]; if (c && !(c.now && c.now.stop > Date.now()) && !(this.tried > Date.now() - 30000)) { this.tried = Date.now(); delete this.asked[p]; this.part(p).catch(() => {}); } }
}

const Programme = {
  time(t) { const d = new Date(t); return d.getHours() + ':' + two(d.getMinutes()); },
  part(p) { return p ? Math.max(0, Math.min(1, (Date.now() - p.start) / (p.stop - p.start))) : 0; },
  left(p) { return long(Math.max(60, (p.stop - Date.now()) / 1000)) + ' left'; },
  day(t) {
    const d = new Date(t), n = new Date(), days = Math.round((new Date(d.getFullYear(), d.getMonth(), d.getDate()) - new Date(n.getFullYear(), n.getMonth(), n.getDate())) / 864e5);
    return days === 0 ? 'Today' : days === 1 ? 'Tomorrow' : ['Sunday', 'Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday'][d.getDay()];
  }
};
/** The mark of a channel; its first letters until that comes, and when it has none. */
function sign(c, wide, high) {
  const e = put(el('div', 'sign-of'), el('span', '', c.name.split(/\s+/).map(w => w[0]).slice(0, 3).join('').toUpperCase()));
  e.style.cssText = 'width:' + wide + 'px;height:' + high + 'px;line-height:' + high + 'px';
  if (c.picture) { const i = img(Home.base + c.picture + '?ApiKey=' + Home.token), on = i.onload; i.onload = () => { e.classList.add('there'); if (on) on.call(i); }; put(e, i); }
  return e;
}
/** The numbers of the remote, one after the other: `go(12)` once no more come. */
class Typed {
  constructor(page, go) { this.e = put(page.e, el('div', 'number')).lastChild; this.e.style.display = 'none'; this.go = go; this.n = ''; }
  key(k) {
    if (!/^\d$/.test(k)) return false;
    if (App.repeat) return true;
    this.n = (this.n + k).slice(-5); this.say(this.n);
    clearTimeout(this.soon);
    this.soon = setTimeout(() => { const n = this.n; this.n = ''; this.say(''); this.go(+n); }, 1300);
    return true;
  }
  say(words) { this.e.textContent = words; this.e.style.display = words ? '' : 'none'; clearTimeout(this.gone); }
  none(n) { this.say('No channel ' + n); this.gone = setTimeout(() => this.say(''), 2500); }
  end() { clearTimeout(this.soon); clearTimeout(this.gone); }
}

class Live extends Page {
  constructor() {
    super({ place: 'live' });
    Light.set('');
    this.groups = this.add(new Pane({ left: 130, top: 48, wide: 440, high: 1032, anchor: 340 }));
    this.channels = this.add(new Pane({ left: 510, top: 48, wide: 760, high: 1032, anchor: 432 }));
    this.told = put(this.e, el('div', 'told')).lastChild;
    this.guide = this.add(new Pane({ left: 1290, top: 420, wide: 630, high: 660, anchor: 180 }));
    this.typed = new Typed(this, n => this.look({ number: n }).catch(e => { if (e.code === 404) this.typed.none(n); }));
    this.lists = {}; this.group = null;
    this.wait(60, 700, 96, 0);
    this.minute = setInterval(() => { if (this === App.page) { const r = this.channels.row; if (r && this.list) { this.list.fresh(this.channels.at); this.channels.rows.forEach(x => { if (x.e && x.e.parentNode) x.again(); }); this.mark(); } } }, 30000);
    this.load();
  }
  end() { clearInterval(this.minute); this.typed.end(); this.over = true; }
  load() {
    Channels.ask('').then(r => {
      if (this.over) return;
      this.there();
      const all = [{ id: '', name: 'All channels', count: r.count }];
      const own = r.groups.filter(g => g.own), of = r.groups.filter(g => !g.own);
      this.l = own.slice(0, 1).concat(all, own.slice(1), of);
      this.groups.set(this.l.map((g, n) => {
        const e = put(el('div', 'group ring-in' + (n && !g.own && this.l[n - 1].own ? ' first' : '')), el('span', 'cut', g.name));
        g.e = e;
        return new Row({ high: 68, flow: [{ e, ok: () => this.enter(g.id), light: () => { clearTimeout(this.soon); this.soon = setTimeout(() => this.choose(g.id), 250); } }] });
      }));
      if (!r.count) return this.say('No channels here');
      if (this.group != null) { const id = this.group; this.lists = {}; this.group = null; return this.choose(this.l.some(g => g.id === id) ? id : ''); }
      const first = this.l[0].count ? this.l[0].id : '';
      this.choose(first).then(() => r.last ? this.look({ at: r.last }) : this.enter(first)).catch(() => this.enter(first));
    }, e => { this.there(); if (e.code !== 401) this.say('Home does not answer. Is it switched on?'); });
  }
  /** Another group, with the highlight where it was in it. */
  choose(id, list) {
    clearTimeout(this.soon);
    if (this.group === id && !list) return Promise.resolve();
    if (this.list && this.group != null) this.list.was = this.channels.at;
    this.group = id;
    const l = this.list = this.lists[id] = list || this.lists[id] || new Channels(id);
    this.l.forEach(g => g.e.classList.toggle('picked', g.id === id));
    return l.part(0).catch(() => {}).then(() => {
      if (this.over || this.list !== l) return;
      l.came = (from, n) => { if (this.list === l) { for (let k = from; k < from + n; k++) { const r = this.channels.rows[k]; if (r && r.e) r.again(); } if (this === App.page) this.mark(); } };
      this.channels.at = l.was || 0;
      const rows = [];
      for (let n = 0; n < l.count; n++) rows.push(new Row({ high: 108, fit: 1, step: 0, count: 1, card: () => this.channel(l, n) }));
      this.channels.set(rows);
      this.say(l.count ? '' : id === 'hearts' ? 'No favourites yet. The heart beside a channel puts it here.' : 'Nothing here');
      if (this.said) this.said.style.left = '536px';
      if (!l.count) { empty(this.told); this.of = null; this.guide.set([]); this.pane = this.groups; }
      // The highlight is still on the group: the right side already tells of its first channel.
      else if (this.pane === this.groups && l.got[this.channels.at]) this.tell(l.got[this.channels.at]);
      this.mark();
    });
  }
  /** Into the channels of a group. */
  enter(id) { return this.choose(id).then(() => { this.groups.at = this.l.findIndex(g => g.id === id); if (this.channels.rows.length) this.pane = this.channels; this.mark(); }); }
  /** To one channel, by its number or its id. */
  look(what) {
    return this.list.find(what).then(r => this.choose(r.list.group, r.list).then(() => {
      this.groups.at = this.l.findIndex(g => g.id === r.list.group);
      this.channels.at = r.at; this.pane = this.channels; this.mark();
    }));
  }
  channel(l, n) {
    const c = l.get(n);
    if (!c) return { e: el('div', 'channel') };
    const words = put(el('div', 'words'), el('div', 'cut semi', c.name), el('div', 'cut soft', c.now ? c.now.name : ''));
    if (c.now) put(words, put(el('div', 'bar'), el('i'))).lastChild.firstChild.style.width = Math.round(Programme.part(c.now) * 100) + '%';
    const e = put(el('div', 'channel ring-in'), el('span', 'no', c.number > 0 ? c.number : ''), sign(c, 116, 72), words, c.heart ? icon('heart_full', 26) : null);
    return { e, c, light: () => this.tell(c), ok: () => App.open(new LivePlayer(l, n)) };
  }
  /** What is on, and the programmes that follow, once the highlight rests. */
  tell(c, p) {
    const now = p || c.now, e = empty(this.told);
    put(e, el('p', 'soft semi cut', c.name), el('h1', 'two', now ? now.name : c.name));
    if (now) put(e, el('p', 'semi', (Programme.day(now.start) === 'Today' ? '' : Programme.day(now.start) + ', ') + Programme.time(now.start) + ' to ' + Programme.time(now.stop) + (Programme.part(now) > 0 && Programme.part(now) < 1 ? ', ' + Programme.left(now) : '')));
    if (now && now.about) put(e, el('p', 'about four', now.about));
    if (p || this.of === c.id) return;
    this.of = c.id; this.guide.at = 0;
    this.guide.set([this.tools(c)]);
    clearTimeout(this.later);
    this.later = setTimeout(() => Channels.ask('/guide', { id: c.id }).then(r => { if (!this.over && this.of === c.id) { this.guide.set([this.tools(c)].concat(this.programmes(c, r.programmes))); this.mark(); } }, () => {}), 350);
  }
  tools(c) {
    const change = () => {
      const on = !c.heart;
      c.heart = on; draw();
      Channels.say('heart', { id: c.id, on }).then(() => { delete this.lists.hearts; if (this.group === 'hearts') this.group = null; this.channels.rows.forEach(r => { if (r.e && r.e.parentNode) r.again(); }); this.count(on ? 1 : -1); }, () => { c.heart = !on; draw(); });
    };
    const heart = round('heart', '', change), draw = () => { heart.e.classList.toggle('picked', c.heart); heart.e.replaceChild(icon(c.heart ? 'heart_full' : 'heart', 32), heart.e.firstChild); heart.e.lastChild.textContent = c.heart ? 'Favourite' : 'Add to favourites'; };
    draw();
    const back = () => this.tell(c);
    const watch = button('play', 'Watch', () => this.channels.row.thing().ok(), true);
    watch.light = heart.light = back;
    return new Row({ high: 136, flow: [watch, heart] });
  }
  count(by) { const g = this.l[0]; g.count += by; }
  programmes(c, l) {
    let day = 'Today';
    return l.filter(p => p.stop > Date.now()).slice(0, 80).map(p => {
      const d = Programme.day(p.start), first = d !== day; day = d;
      const e = put(el('div', 'programme ring-in'), el('span', 'no', Programme.time(p.start)), el('span', 'cut', p.name));
      return new Row({ title: first ? d : '', high: first ? 112 : 58, flow: [{ e, light: () => this.tell(c, p), ok: () => { if (Programme.part(p) > 0) this.channels.row.thing().ok(); } }] });
    });
  }
  key(k) {
    if (this.typed.key(k)) return;
    if ((k === 'next' || k === 'previous') && this.channels.rows.length) { this.pane = this.channels; this.channels.at = Math.max(0, Math.min(this.channels.rows.length - 1, this.channels.at + (k === 'next' ? -8 : 8))); return this.mark(); }
    // Left from the programmes is one level back, whatever is highlighted there.
    if (k === 'back' && this.pane !== this.groups && this.pane !== this.channels) { this.pane = this.channels; return this.mark(); }
    if (k === 'back' && this.pane === this.channels) { this.pane = this.groups; return this.mark(); }
    super.key(k);
  }
  /** Back from a channel, which may be another one by now. */
  again() {
    const n = this.watched; this.watched = null;
    this.of = null;
    if (n && n.list !== this.list) return this.choose(n.list.group, n.list).then(() => { this.channels.at = n.at; this.pane = this.channels; this.mark(); });
    if (n) { this.channels.at = n.at; this.channels.rows.forEach(r => { if (r.e && r.e.parentNode) r.again(); }); return this.mark(); }
    this.load();
  }
}
