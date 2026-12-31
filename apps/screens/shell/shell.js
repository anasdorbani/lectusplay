'use strict';
// What is installed on a TV: it finds Home, makes sure that it is the right one, and shows the app that Home gives (apps/screens/web) in a frame.
// It keeps the token, and gives it to nobody who has not proven to be this Home (docs/home.md, "Away from home").

const E = document.getElementById('app');
const Mine = { get at() { return Kept.get('at'); }, get token() { return Kept.get('token'); }, get home() { return Kept.get('home'); } };
let entered = false, frame = null, address = null, nonce = '', waiting = 0, page = null, asked = 0, left = [], strange = [];
/** The addresses of Home for at home and away, as Home itself told them, and those that were typed. */
const Places = {
  read(k) { try { return JSON.parse(Kept.get(k) || '[]').filter(a => typeof a === 'string' && place(a) === a); } catch (e) { return []; } },
  keep(k, l) { Kept.set(k, JSON.stringify(l)); },
  /** The one that was good last comes first. */
  all() { return [Mine.at].concat(Places.read('places'), Places.read('typed')).filter((a, n, l) => a && l.indexOf(a) === n); },
  forget() { Kept.set('places', ''); Kept.set('typed', ''); }
};

/** An address as Home writes it itself (Place::read in apps/core/src/proof.rs): "192.168.1.20:18333", "https://films.example.org/tv"; '' when it is none. */
function place(typed) {
  const m = /^(https?:\/\/)?([^\/?#]+)([^?#]*)/i.exec(typed.trim());
  if (!m) return '';
  const https = /^https/i.test(m[1] || ''), p = /^([a-z0-9._-]+|\[[0-9a-f:.]+\])(?::(\d{1,5}))?$/i.exec(m[2]);
  if (!p || p[2] && (+p[2] < 1 || +p[2] > 65535)) return '';
  const port = p[2] ? +p[2] : https ? 443 : 18333, host = p[1].toLowerCase(), path = m[3].replace(/\/+$/, '');
  if (!https) return host + ':' + port;
  return /^[\w\/.~-]{0,100}$/.test(path) && !/\/\/|(^|\/)\.\.(\/|$)/.test(path) ? 'https://' + host + (port === 443 ? '' : ':' + port) + path : '';
}
function base(at) { return at.indexOf('https://') ? 'http://' + at : at; }

const text = s => utf8(s);
/** What the device and Home both know since joining. */
function shared() { return Sha.hmac(Sha.hash(text(Mine.token)), text('lectusplay proof')); }
function question(at) { return { nonce, at, who: hex(Sha.hmac(shared(), text('device\n' + nonce + '\n' + at))) }; }
function answer(at) { return hex(Sha.hmac(shared(), text('home\n' + nonce + '\n' + at + '\n' + Mine.home))); }

/** Whether anything answers there. What it says cannot be read from a file, and nothing is told to it. */
function knock(at, most) {
  return new Promise(ok => {
    setTimeout(() => ok(false), most);
    fetch(base(at) + '/v1/hello', { mode: 'no-cors', cache: 'no-store' }).then(() => ok(true), () => ok(false));
  });
}

// ---- the frame

/** `others` are asked when it is not Home. */
function open(at, others) {
  clear();
  address = at; left = others || [];
  frame = put(E, el('iframe')).lastChild;
  frame.allow = 'autoplay; fullscreen';
  frame.src = base(at) + '/tv/';
  waiting = setTimeout(() => next(nobody), left.length ? 9000 : 15000);
}
function tell(m) { m.lectusplay = 1; if (frame) frame.contentWindow.postMessage(m, base(address).split('/').slice(0, 3).join('/')); }
window.addEventListener('message', e => {
  const m = e.data;
  if (!frame || e.source !== frame.contentWindow || !m || m.lectusplay !== 1) return;
  if (m.ready) {
    clearTimeout(waiting);
    if (!Mine.token) return enter('');
    nonce = random(16);
    tell({ prove: question(address) });
  } else if (m.proof !== undefined) {
    if (!Mine.token || !nonce) return;
    const good = m.proof && m.proof.proof === answer(address);
    nonce = '';
    if (good) return enter(Mine.token);
    next(stranger);
  } else if (!entered) return;
  else if (m.joined && typeof m.joined.token === 'string') { Kept.set('token', m.joined.token); Kept.set('home', String(m.joined.home || '')); Kept.set('at', address); Places.forget(); typed(); }
  else if (m.gone) { Kept.set('token', ''); Kept.set('home', ''); Places.forget(); }
  // Only from a Home that has proven itself: anybody else could lead this TV anywhere.
  else if (Array.isArray(m.places)) { if (Mine.token) Places.keep('places', m.places.slice(0, 20).filter(a => typeof a === 'string' && place(a) === a)); }
  else if (m.lost) lost();
  else if (m.leave) leave();
});
function enter(token) {
  let id = Kept.get('id');
  if (!id) Kept.set('id', id = random(8));
  Kept.set('at', address); if (token) typed();
  entered = true; strange = [];
  tell({ enter: { token, id, name: Tv.name } });
  frame.classList.add('on'); frame.focus();
}
/** Keeps the address in use beside those that Home tells, four at most. */
function typed() { if (Places.read('places').indexOf(address) < 0) Places.keep('typed', [address].concat(Places.read('typed').filter(a => a !== address)).slice(0, 4)); }
function clear() { clearTimeout(waiting); asked++; empty(E); entered = false; frame = null; page = null; }

// ---- finding Home

/** By hand: also those where somebody else answered. */
function again() { strange = []; start(); }
function start() {
  clear();
  const l = Places.all();
  if (!l.length) return look();
  wait('');
  search(l, nobody);
}
/** All of them, each a moment after the one before it. The first that answers is opened, and has to prove that it is Home. */
function search(l, none) {
  const n = asked;
  let out = l.length, found = false;
  l.forEach((at, k) => setTimeout(() => {
    if (n !== asked || found) return;
    knock(at, 6000).then(yes => {
      if (n !== asked || found) return;
      if (yes) { found = true; open(at, l.filter(a => a !== at)); } else if (!--out) none();
    });
  }, k * 250));
}
/** What answered was not Home: the ones that are left. */
function next(none) {
  strange.push(address);
  const l = left, was = address, end = () => { address = was; none(); };
  if (!l.length) return end();
  clear(); wait(''); left = [];
  search(l, end);
}
/** Home does not answer any more. When it does elsewhere, such as after the TV came into another network, it is opened there. */
function lost() {
  const n = asked, was = address;
  if (lost.now) return;
  lost.now = true;
  setTimeout(() => { lost.now = false; }, 20000);
  knock(was, 5000).then(yes => { if (!yes && n === asked) search(Places.all().filter(a => a !== was), () => {}); });
}
/** Asks everybody in the network of this TV. Only when the TV tells its own address, else it is typed. */
function look() {
  const n = asked;
  own().then(ip => {
    if (n !== asked) return;
    const p = /^(10|172|192)\.\d+\.\d+\./.exec(ip || '');
    if (!p) return type('');
    wait('Looking for Home');
    const all = [];
    for (let i = 1; i < 255; i++) all.push(p[0] + i + ':18333');
    let found = false, busy = 0;
    (function more() {
      if (found || n !== asked) return;
      if (!all.length && !busy) return type(p[0]);
      while (all.length && busy < 24) { const at = all.shift(); busy++; knock(at, 1500).then(yes => { busy--; if (yes && !found && n === asked) { found = true; open(at); } else more(); }); }
    })();
  });
}
/** The address of this TV in the home network, or ''. */
function own() {
  return new Promise(ok => {
    setTimeout(() => ok(''), 3000);
    try { if (window.webapis) return ok(window.webapis.network.getIp()); } catch (e) { /* no right to know it */ }
    const Bridge = window.PalmServiceBridge || window.WebOSServiceBridge;
    if (!Bridge) return ok('');
    const b = window.lunaBridge = new Bridge();
    b.onservicecallback = t => { let s = {}; try { s = JSON.parse(t); } catch (e) { /* nothing then */ } ok((s.wired && s.wired.ipAddress) || (s.wifi && s.wifi.ipAddress) || ''); };
    b.call('luna://com.webos.service.connectionmanager/getStatus', '{}');
  });
}

// ---- pages

function wait(words) { put(empty(E), el('p', 'wait', words)); page = null; }
/** Rows of keys: [{e, ok}], and where the highlight is. */
function choose(rows, x, y) {
  page = { rows, x, y, move() { rows.forEach(r => r.forEach(k => k.e.classList.remove('on'))); const r = rows[page.y]; page.x = Math.min(page.x, r.length - 1); r[page.x].e.classList.add('on'); } };
  rows.forEach((r, b) => r.forEach((k, a) => { k.e.onmousemove = () => { page.x = a; page.y = b; page.move(); }; k.e.onclick = k.ok; }));
  page.move();
}
function said(title, words, buttons) {
  clear();
  const t = put(el('div', 'words'), el('h1', '', title), el('p', '', words)), keys = el('div', 'keys');
  choose(buttons.map(b => [{ e: put(keys, el('div', 'key', b[0])).lastChild, ok: b[1] }]), 0, 0);
  for (let i = 0; i < keys.children.length; i++) keys.children[i].style.cssText = 'width:520px;float:none';
  keys.style.top = '330px';
  put(E, t, keys);
}
function nobody() {
  said('Home does not answer', 'Is it switched on? ' + (address || Mine.at), [['Try again', again], ['Another address', () => type('')]]);
  // Home may only be starting. Where somebody else answered nothing is asked again by itself, or this page would come and go.
  const n = asked, at = address || Mine.at, l = [at].concat(Places.all().filter(a => a !== at)).filter(a => strange.indexOf(a) < 0);
  (function later() { setTimeout(() => { if (n === asked && l.length) search(l, later); }, 5000); })();
}
function stranger() { said('This is another Home', 'At ' + address + ' is not the Home that this TV joined.', [['Try again', again], ['Join this one', () => { Kept.set('token', ''); Kept.set('home', ''); Places.forget(); open(address); }], ['Another address', () => type('')]]); }

function type(begin) {
  clear();
  let typed = begin;
  const box = el('div', 'typed', typed || ' '), keys = el('div', 'keys'), rows = [];
  const press = k => { typed = k === 'erase' ? typed.slice(0, -1) : (typed + k).slice(0, 120); box.textContent = typed || ' '; };
  const go = () => { const at = place(typed); if (at) { address = at; const n = asked; box.textContent = typed + ' …'; knock(at, 6000).then(yes => { if (n !== asked) return; if (yes) open(at); else nobody(); }); } };
  ['123456', '7890.:', 'abcdef', 'ghijkl', 'mnopqr', 'stuvwx', 'yz-/'].forEach(l => rows.push(l.split('').map(k => ({ e: put(keys, el('div', 'key', k)).lastChild, ok: () => press(k) }))));
  rows[6].push({ e: put(keys, put(el('div', 'key wide'), icon('erase', 34))).lastChild, ok: () => press('erase') });
  const ok = el('div', 'key wide', 'Connect'); ok.style.width = '648px';
  rows.push([{ e: put(keys, ok).lastChild, ok: go }]);
  put(E, put(el('div', 'words'), el('h1', '', 'Where is your Home?'), el('p', '', 'Its address stands on a phone or a computer where LectusPlay is open, under Your devices.'), box), keys);
  choose(rows, 0, 0);
  page.press = press;
}

// ---- keys

/** Out of the app: LG wants its own start page then, Samsung the end of the app. */
function leave() {
  if (window.tizen) return window.tizen.application.getCurrentApplication().exit();
  const w = window.webOSSystem || window.PalmSystem;
  if (w && w.platformBack) return w.platformBack();
  window.close();
}
window.addEventListener('keydown', e => {
  let k = Tv.key(e.keyCode);
  if (k === 'erase' && !(page && page.press)) k = 'back';
  if (!k) return;
  e.preventDefault();
  // Most keys go into the frame by themselves, which has the focus.
  if (frame && frame.classList.contains('on')) return tell({ key: k });
  if (k === 'back') return leave();
  if (!page) return;
  if (page.press && (/^\d$/.test(k) || k === 'erase')) return page.press(k);
  if (k === 'ok') return page.rows[page.y][page.x].ok();
  if (k === 'left' && page.x) page.x--; else if (k === 'right') page.x++;
  else if (k === 'up' && page.y) page.y--; else if (k === 'down' && page.y < page.rows.length - 1) page.y++;
  page.move();
});
window.addEventListener('focus', () => { if (frame && frame.classList.contains('on')) frame.focus(); });
(function () {
  const fit = () => { const s = Math.min(window.innerWidth / 1920, window.innerHeight / 1080) || 1; E.style.transform = s === 1 ? '' : 'scale(' + s + ')'; };
  window.addEventListener('resize', fit); fit();
  Tv.keys(); start();
})();
