'use strict';
// Coming in: joining this Home, and who is watching.

/** Digits to press, in rows of `wide`. */
function pad(press, wide) {
  const l = '1234567890'.split('').concat('erase'), rows = [];
  for (let i = 0; i < l.length; i += wide) rows.push(new Row({ high: 80, grid: true, flow: l.slice(i, i + wide).map(k => ({ e: k === 'erase' ? put(el('div', 'key'), icon('erase', 34)) : el('div', 'key', k), ok: () => press(k) })) }));
  return rows;
}
/** So many digits, and what comes of them: `done(typed)` gives a promise of true, or of false for wrong ones. */
class Digits extends Page {
  constructor(title, under, many, hidden, done) {
    super({ menu: false });
    this.many = many; this.hidden = hidden; this.done = done; this.typed = '';
    const t = el('div'), m = el('div');
    t.style.cssText = 'position:absolute;left:360px;top:300px;width:700px'; m.className = 'digits';
    put(this.e, el('div', 'glow'), put(t, put(el('h1', '', title)), under ? el('p', 'soft', under) : null, m));
    t.firstChild.style.cssText = 'font-size:64px;line-height:76px;margin-bottom:16px';
    this.show = m;
    this.add(new Pane({ left: 1130, top: 330, wide: 420, high: 420 })).set(pad(k => this.press(k), 3));
    this.draw();
  }
  draw() { empty(this.show); for (let i = 0; i < this.many; i++) put(this.show, el('i', '', this.typed[i] ? this.hidden ? '•' : this.typed[i] : '')); }
  press(k) {
    if (this.busy) return;
    this.show.classList.remove('wrong');
    this.typed = k === 'erase' ? this.typed.slice(0, -1) : (this.typed + k).slice(0, this.many);
    this.draw();
    if (this.typed.length < this.many) return;
    this.busy = true;
    this.done(this.typed).then(ok => { this.busy = false; if (!ok) { this.typed = ''; this.draw(); this.show.classList.add('wrong'); } });
  }
  key(k) { if (/^\d$/.test(k)) this.press(k); else if (k === 'back' && this.typed && !this.busy) this.press('erase'); else super.key(k); }
}

class Join extends Page {
  constructor() {
    super({ menu: false });
    this.box = el('div', 'middle');
    put(this.e, el('div', 'glow'), this.box);
    this.add(new Pane({ left: 0, top: 0, wide: 1920, high: 1 }));
    this.begin();
  }
  end() { this.over = true; }
  words(title, text) { empty(this.box); this.pane.set([]); put(this.box, put(el('div', 'mid'), el('h1', '', title), text ? el('p', 'soft', text) : null)); this.box.firstChild.lastChild.style.marginTop = '24px'; App.mark(null); }
  /** Tries again after a moment, as long as this page is there. */
  later(ms) { setTimeout(() => { if (!this.over) this.begin(); }, ms); }
  begin() {
    if (this.over) return;
    Home.ask('GET', '/v1/hello').then(h => {
      Home.id = h.id;
      // The first one here makes the account of the admin, which nobody wants to do with a remote.
      if (h.new) { this.words('This Home is new', 'Open ' + Home.at + ' on a phone or a computer first.'); return this.later(4000); }
      return Home.ask('POST', '/v1/ask', { device: App.device() }).then(a => this.show(a));
    }).catch(e => {
      if (this.over) return;
      // Away from home nobody is asked; a code always works.
      if (e.why === 'away') return this.code(true);
      this.words(e.code === 429 ? 'One moment' : 'Home does not answer', e.code === 429 ? '' : 'Is it switched on?');
      this.later(e.code === 429 ? 15000 : 4000);
    });
  }
  show(a) {
    if (this.over) return;
    empty(this.box);
    const qr = el('div', 'code'), t = el('div'), n = el('div');
    n.style.cssText = 'display:flex;align-items:center;margin:49px 0 57px';
    const m = el('p', 'big', a.match); m.style.marginRight = '30px';
    const p = el('p', '', 'Or press “Let it in” on any device'); p.style.cssText = 'font-size:30px;line-height:44px;color:#DAD5E4;margin-top:34px';
    const type = button('', 'Type a code', () => this.code());
    put(p, el('br'), document.createTextNode('where LectusPlay is open'));
    put(n, m, el('p', 'soft', 'This number shows there too'));
    // The button is in the text, not in a row that rolls.
    const r = new Row({ high: 90, flow: [type] });
    this.pane.set([r]); r.e.className = ''; r.strip.className = ''; r.strip.style.display = 'flex'; r.e.style.cssText = '';
    put(this.box, qr, put(t, el('h1', '', 'Scan with your phone'), p, n, r.strip));
    this.mark();
    this.squares(qr, (/^https?:/.test(a.at) ? '' : 'http://') + a.at + '/a#' + a.ask);
    this.wait(a);
  }
  squares(into, words) {
    const x = new XMLHttpRequest();
    x.open('POST', Home.base + '/web/qr');
    x.onload = () => {
      if (x.status !== 200) return;
      const s = JSON.parse(x.responseText), n = Math.sqrt(s.length);
      let d = '';
      for (let i = 0; i < s.length; i++) if (s[i] === '1') d += 'M' + i % n + ' ' + Math.floor(i / n) + 'h1v1h-1z';
      put(empty(into), svg(n + ' ' + n, [404, 404], [{ d, fill: '#1B0B33', 'shape-rendering': 'crispEdges' }]));
    };
    x.send(words);
  }
  wait(a) {
    if (this.over) return;
    Home.ask('GET', '/v1/ask/' + a.ask + '?secret=' + a.secret, null, 40000).then(r => {
      if (this.over) return;
      if (r.state === 'wait') return this.wait(a);
      if (r.state === 'yes') return App.joined(r.token);
      if (r.state === 'no') { this.words('Not let in', ''); return this.later(4000); }
      this.begin();
    }, () => this.later(3000));
  }
  code(only) {
    const p = new Digits('Type a code', 'It is on a device that is in: Your devices, Add a device', 6, false, typed =>
      Home.ask('POST', '/v1/join', { code: typed, device: App.device() }).then(r => { App.joined(r.token); return true; }, () => false));
    if (only) p.back = () => App.leave();
    App.open(p);
  }
}

class Who extends Page {
  constructor(people, chosen) {
    super({ menu: false });
    const h = el('h1', 'mid', 'Who is watching?');
    h.style.cssText = 'position:absolute;left:0;top:145px;width:1920px;font-size:64px';
    put(this.e, el('div', 'glow'), h);
    const p = this.add(new Pane({ left: 0, top: 290, wide: 1920, high: 790, anchor: 304, end: true })), rows = [];
    for (let i = 0; i < people.length; i += 5) {
      const some = people.slice(i, i + 5), r = new Row({ high: 304, grid: true, flow: some.map(w => ({ e: this.face(w), ok: () => this.pick(w, chosen) })) });
      rows.push(r);
    }
    p.set(rows);
    const n = Math.max(0, people.findIndex(w => w.who === Kept.get('who')));
    p.at = Math.floor(n / 5); rows[p.at].at = n % 5;
    p.rows.forEach(r => { if (!r.e) r.build(); r.strip.style.cssText = 'justify-content:center;padding:0'; });
  }
  face(w) {
    const e = el('div', 'mid'), r = el('div', 'ring');
    e.style.cssText = 'width:230px;margin:10px 28px 0';
    r.style.cssText = 'width:190px;height:190px;border-radius:50%;margin:10px auto 14px;overflow:hidden';
    put(r, faceOf(w, 190));
    return put(e, r, el('div', 'name cut', w.name));
  }
  pick(w, chosen) {
    if (!w.pin) return chosen(w);
    App.open(new Digits(w.name, 'PIN', 4, true, t => Home.right(w.pin, t).then(ok => { if (ok) chosen(w); return ok; })));
  }
}
/** The face somebody chose, on their colour (design/brand/faces.json). */
function faceOf(w, size) {
  const n = +w.who || 0, all = App.faces, c = all.colors.filter(x => x.name === w.color)[0] || all.colors[n % all.colors.length], f = all.faces.filter(x => x.name === w.face)[0] || all.faces[n % all.faces.length];
  return svg('100 100', [size, size], [{ d: 'M0 0H100V100H0Z', fill: c.tones[0] }].concat(f.layers.map(l => ({ d: l[1], fill: typeof l[0] === 'number' ? c.tones[l[0]] : l[0], 'fill-rule': 'evenodd' }))));
}
