'use strict';
// The daily minutes and the time of the evening. This page says whether something is watched, Home counts and says how much is left (docs/home.md, "Channels ready made").
// Music uses up no minutes; only the evening ends it.

const Time = {
  left: null, sound: null, told: false, was: false, asked: 0,
  /** For whoever has just come in. */
  start() {
    clearInterval(Time.beat);
    Time.left = Time.sound = null; Time.told = false;
    Time.ask(false); Time.beat = setInterval(Time.tick, 1000);
  },
  film() { const v = App.film.querySelector('video'); return !!v && !v.paused && v.readyState > 2; },
  /** Something is open that may not go on once the time is over. */
  open() { return App.page instanceof Player || App.page instanceof LivePlayer; },
  tick() {
    const p = !!Home.token && Time.film();
    if (p !== Time.was || Home.token && (p || Music.on) && Date.now() - Time.asked > 10000) Time.ask(p);
  },
  ask(plays, more) {
    const who = Home.who, body = more ? { more } : { plays };
    if (!more) { Time.was = plays; Time.asked = Date.now(); }
    return Home.ask('POST', '/v1/time?who=' + who, body).then(r => { if (who === Home.who && Home.token) { Time.left = r.left; Time.sound = r.sound; Time.look(); } }, () => {});
  },
  look() {
    const l = Time.left, s = Time.sound;
    if (Music.now && typeof s === 'number' && s <= 0) return Time.over();
    if (l === null || l > 300) { Time.told = false; return; }
    if (l <= 0) { if (Time.open()) Time.over(); return; }
    if (Time.told || !Time.film()) return;
    Time.told = true;
    note('timer', Math.ceil(l / 60) === 1 ? '1 minute left' : Math.ceil(l / 60) + ' minutes left');
  },
  /** Also when Home gives nothing more: 403 `time`. */
  over() {
    if (App.page instanceof TimeUp) return;
    Music.stop(); App.root(new Shelf('home')); App.open(new TimeUp());
  }
};

/** The day is over for who watches: somebody else goes on, or the admin gives more. */
class TimeUp extends Page {
  constructor() {
    super({ menu: false });
    const me = App.people.filter(w => w.who === Home.who)[0] || {}, admin = App.people.filter(w => w.admin)[0] || App.people[0], face = el('div', 'time-up');
    put(this.e, el('div', 'glow'), put(face, put(el('div', 'face'), faceOf(me, 250)), el('h1', '', 'That’s it for today')));
    const flow = [button('', 'Someone else', () => App.who(true))];
    // On a device of their own nobody knows the PIN of somebody else.
    if (admin && admin.pin && /[^0]/.test(admin.pin.hash)) flow.push(button('lock', '30 minutes more', () => App.open(new Digits(admin.name, 'It gives ' + me.name + ' 30 minutes more.', 4, true, t => Home.right(admin.pin, t).then(ok => {
      if (ok) Time.ask(false, 30).then(() => App.root(new Shelf('home')));
      return ok;
    })))));
    const p = this.add(new Pane({ left: 0, top: 640, wide: 1920, high: 200 })), r = new Row({ high: 120, flow });
    p.e.style.overflow = 'visible'; p.set([r]);
    if (!r.e) r.build();
    r.strip.style.cssText = 'justify-content:center;padding:0';
  }
}
