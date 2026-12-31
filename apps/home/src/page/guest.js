// The page of a guest: one title, a player, and watching together with those who asked. The key is behind the # and is sent only to Home itself.
'use strict';
const $ = (id) => document.getElementById(id), video = $('video');
const key = location.hash.slice(1), kept = (k, v) => { try { return v === undefined ? localStorage.getItem(k) : localStorage.setItem(k, v); } catch { return null; } };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms)), clock = () => performance.now();
let token = '', me = {}, title = {}, plays = null, hls = null, room = null, over = false;

const WHY = { link: 'This link is over. Ask for a new one.', full: 'Others are watching with this link now. Try again later.', seat: 'Somebody else watches with this link now.',
  ffmpeg: 'This cannot be played in this browser.', limit: 'This cannot be watched any more.', item: 'This is not there any more.', file: 'This is not there just now.' };
const say = (w) => { $('why').textContent = w; $('why').hidden = !w; };
const no = (e) => WHY[e.why] || (e.why ? 'That did not work. Try again.' : 'LectusPlay cannot be reached just now.');

async function call(method, path, body, more = {}) {
  const r = await fetch('v1/' + path, { method, headers: token ? { Authorization: 'Bearer ' + token } : {}, body: body && JSON.stringify(body), ...more });
  const j = await r.json().catch(() => ({}));
  if (r.ok) return j;
  // Home started anew and knows this browser no more: the link still counts.
  if (r.status === 401 && token && !more.again) { await enter(); return call(method, path, body, { ...more, again: true }); }
  throw Object.assign(new Error(j.why), { why: j.why || 'bad' });
}
async function enter() {
  token = '';
  const j = await call('POST', 'guest', { key, name: kept('name') || '' });
  token = j.token; me = j; title = j.title;
}

const time = (ms) => { const m = Math.round(ms / 60000), h = Math.floor(m / 60); return !m ? '' : h ? `${h} h ${m % 60} min` : `${m} min`; };
const line = (p) => p.season != null && p.episode != null ? `${p.episode}. ${p.name}` : p.name;
async function picture(id, look) {
  const r = await fetch(`v1/guest/picture/${id}/${look}`, { headers: { Authorization: 'Bearer ' + token } });
  return r.ok ? URL.createObjectURL(await r.blob()) : '';
}
function show() {
  document.title = title.name;
  $('from').textContent = me.from ? `${me.from} shares this with you` : 'Shared with you';
  $('name').textContent = title.show ? `${title.show}: ${title.name}` : title.name;
  const meta = $('meta'); meta.replaceChildren();
  const add = (t, star) => { if (!t) return; const b = document.createElement(star ? 'b' : 'span'); if (star) b.innerHTML = '<svg viewBox="0 0 24 24" style="width:18px;height:18px"><path fill="#fbbf24" d="M12 2.5l2.9 6 6.6.9-4.8 4.6 1.2 6.5L12 17.4l-5.9 3.1 1.2-6.5L2.5 9.4l6.6-.9Z"/></svg>'; b.append(t); meta.append(b); };
  add(title.year); add(time(title.ms)); add(title.rating && title.rating.toFixed(1), true); add(title.age);
  $('story').textContent = title.story || '';
  const until = new Date(me.until), day = (until - Date.now()) < 6 * 864e5 ? { weekday: 'long' } : { day: 'numeric', month: 'long' };
  $('until').textContent = `Until ${until.toLocaleDateString('en', day)}, ${until.toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' })}`;
  const l = title.parts; let season = null;
  $('parts').replaceChildren(...l.flatMap((p) => {
    const b = document.createElement('button'), s = document.createElement('span'), i = document.createElement('i');
    s.textContent = line(p); i.textContent = time(p.ms); b.append(s, i); b.onclick = () => play(p);
    if (p.season == null || p.season === season) return [b];
    season = p.season;
    const h = document.createElement('h2'); h.textContent = season ? `Season ${season}` : 'Specials'; return [h, b];
  }));
  const next = first(), at = next && place(next);
  $('play').hidden = !next;
  $('go').textContent = !next ? '' : at ? 'Go on' : next.sort === 'Photo' ? 'Look' : 'Play';
  $('play').onclick = () => play(first());
}
/// Where somebody was in it, in seconds; -1 when it was seen.
const place = (p) => Number(kept(`${me.who}:${p.id}`)) || 0;
const all = () => title.parts.length ? title.parts : title.plays ? [title] : [];
const first = () => all().find((p) => place(p) > 0) || all().find((p) => place(p) === 0) || all()[0];

/// What this browser plays, as apps made for Jellyfin say it.
function profile() {
  const v = document.createElement('video'), mse = window.MediaSource || window.ManagedMediaSource;
  const can = (t) => !!((mse && mse.isTypeSupported(t)) || v.canPlayType(t));
  const has = (l) => l.filter((x) => can(x[1])).map((x) => x[0]).join(',');
  const video = ['h264', has([['hevc', 'video/mp4; codecs="hvc1.2.4.L153.B0"'], ['av1', 'video/mp4; codecs="av01.0.08M.08"'], ['vp9', 'video/mp4; codecs="vp09.00.51.08"']])].filter(Boolean).join(',');
  const sound = ['aac,mp3', has([['ac3', 'audio/mp4; codecs="ac-3"'], ['eac3', 'audio/mp4; codecs="ec-3"'], ['opus', 'audio/mp4; codecs="opus"'], ['flac', 'audio/mp4; codecs="flac"']])].filter(Boolean).join(',');
  const songs = [['mp3', 'audio/mpeg'], ['flac', 'audio/flac'], ['ogg', 'audio/ogg; codecs="vorbis"'], ['wav', 'audio/wav'], ['mp4', 'audio/mp4; codecs="mp4a.40.2"']].filter((x) => can(x[1]));
  const most = (Codec, Property, Value, Condition = 'LessThanEqual') => ({ Type: 'Video', Codec, Conditions: [{ Condition, Property, Value, IsRequired: false }] });
  return {
    DirectPlayProfiles: [{ Type: 'Video', Container: 'mp4', VideoCodec: video, AudioCodec: sound }, ...(can('video/webm; codecs="vp9"') ? [{ Type: 'Video', Container: 'webm', VideoCodec: 'vp8,vp9,av1', AudioCodec: 'opus,vorbis' }] : []),
      ...songs.map((s) => ({ Type: 'Audio', Container: s[0] }))],
    TranscodingProfiles: [{ Type: 'Video', Container: 'mp4', Protocol: 'hls', VideoCodec: video.split(',').filter((c) => c !== 'vp9').join(','), AudioCodec: 'aac' }, { Type: 'Audio', Container: 'mp4', Protocol: 'hls', AudioCodec: 'aac' }],
    CodecProfiles: [most('h264', 'VideoBitDepth', '8'), most('hevc,av1,vp9', 'VideoRangeType', 'SDR|HDR10|HDR10Plus|HLG|DOVIWithHDR10', 'EqualsAny')],
  };
}
const script = (src) => new Promise((yes, no) => { const s = document.createElement('script'); s.src = src; s.onload = yes; s.onerror = no; document.head.append(s); });

/// The link is over, in the middle of it.
function ends() {
  over = true; close(false); say(WHY.link);
  $('play').hidden = true; $('until').textContent = ''; $('parts').replaceChildren();
}

let turn = 0;
async function play(p, from) {
  const mine = ++turn;
  if (plays && plays.p !== p) remember();
  say(''); $('said').textContent = '';
  if (!p) return;
  let t;
  const at = from ?? Math.max(0, place(p));
  try { t = await call('POST', 'guest/play', { item: p.id, profile: profile(), from: Math.round(at) }); } catch (e) { if (mine === turn) { close(false); say(no(e)); } return; }
  if (mine !== turn) return;
  empty();
  plays = { p, at };
  $('player').hidden = false; $('photo').hidden = t.sort !== 'photo'; video.hidden = t.sort === 'photo';
  if (t.sort === 'photo') { $('photo').src = t.url; $('photo').alt = p.name; return; }
  video.poster = t.sort === 'song' ? t.picture : '';
  for (const w of t.words) { const k = document.createElement('track'); Object.assign(k, { kind: 'subtitles', label: w.name || w.language || 'Subtitles', srclang: w.language, src: w.url }); video.append(k); }
  const native = video.canPlayType('application/vnd.apple.mpegurl');
  if (!t.url.endsWith('.m3u8') || (native && !window.MediaSource)) video.src = t.url;
  else {
    try { if (!window.Hls) await script('hls.js'); } catch { /* a Home without the web app has none */ }
    if (mine !== turn) return;
    if (window.Hls && Hls.isSupported()) {
      hls = new Hls({ startPosition: at || -1, enableWorker: false });
      hls.on(Hls.Events.ERROR, (_, d) => { if (d.fatal) failed(); });
      hls.loadSource(t.url); hls.attachMedia(video);
    } else if (native) video.src = t.url;
    else { close(false); say(WHY.ffmpeg); return; }
  }
  quiet(); video.play().catch(() => {});
}
function empty() {
  if (hls) hls.destroy();
  hls = null; plays = null; quiet();
  video.replaceChildren(); video.removeAttribute('src'); video.load();
}
const failed = () => { if (plays) { close(false); say(WHY.ffmpeg); } };
function remember() {
  if (!plays || plays.p.sort === 'Photo' || !video.duration) return;
  const at = video.currentTime, done = at > video.duration * .92;
  if (at > 20 || done) kept(`${me.who}:${plays.p.id}`, done ? -1 : Math.floor(at));
}
function close(tell = true) {
  remember(); turn++;
  if (tell && plays) call('POST', 'guest/am', {}, { keepalive: true }).catch(() => {});
  empty(); $('player').hidden = true;
  if (document.fullscreenElement) document.exitFullscreen().catch(() => {});
  if (room && tell) out();
  if (title.parts) show();
}
video.addEventListener('loadedmetadata', () => { if (plays && plays.at && !hls) video.currentTime = plays.at; });
video.addEventListener('error', () => { if (video.getAttribute('src')) failed(); });
video.addEventListener('ended', () => {
  if (!plays) return;
  remember();
  const l = all(), next = l[l.findIndex((p) => p.id === plays.p.id) + 1];
  if (room) { if (next) call('POST', `together/${room.id}/title`, { title: named(next), at: 0, step: room.step }).then(heard, () => {}); return; }
  if (next && next.sort !== 'Photo') play(next, 0); else close();
});
$('close').onclick = () => close();
addEventListener('keydown', (e) => { if (e.key === 'Escape' && !$('player').hidden && !document.fullscreenElement) close(); });
addEventListener('pagehide', () => { if (plays) { remember(); call('POST', 'guest/am', {}, { keepalive: true, again: true }).catch(() => {}); } });

/// Home knows that somebody watches, and keeps the place for them.
function am() {
  if (!plays) return;
  const p = plays, photo = p.p.sort === 'Photo';
  remember();
  call('POST', 'guest/am', { at: photo ? 0 : video.currentTime, length: photo ? 0 : video.duration || 0, paused: photo || video.paused }).catch((e) => {
    // Long asleep, and the place went to somebody else or is just free: once more from here.
    if (e.why === 'seat' && plays === p) { if (video.paused) close(false); else play(p.p, video.currentTime); }
    if (e.why === 'link') ends();
  });
}
setInterval(am, 25000);
for (const e of ['play', 'pause']) video.addEventListener(e, () => setTimeout(am, 50));

// ---- together (docs/home.md, "Watching together")

/// What a device does to stay with its room, as apps/home/together/src/follow.rs has it.
function follow(r, m, now) {
  const to = r.runs ? r.at + Math.max(0, now - r.when) : r.at, cost = r.runs ? Math.min(Math.max(m.cost, 0), 5000) : 0;
  if (m.step !== r.step) return ['jump', to + cost];
  if (m.loads) return ['wait'];
  const d = m.ms - to, far = Math.abs(d);
  if (!r.runs || now < r.when) return far > 2000 ? ['jump', to] : ['stand'];
  if (d > 5000 || d < (m.speeds ? -1000 : -2000)) return ['jump', to + cost];
  if (d > 1000 || (!m.plays && d > 25)) return ['stand'];
  if (!m.speeds) return d > 500 ? ['stand'] : ['play', 100];
  if (far <= (m.fixing ? 25 : 80)) return ['play', 100];
  const n = Math.min(Math.ceil(far / 100), 5);
  return ['play', d > 0 ? 100 - n : 100 + n];
}
let names = {}, asked = null, step = 0, jumped = 0, cost = 1000, looks = [], answers = [], self = {}, told = {}, doneSaid = 0;
/// The next one of these that the player tells is not from a person.
function quiet(...l) { for (const e of l.length ? l : ['play', 'pause', 'seeked']) self[e] = clock() + (e === 'seeked' ? 5000 : 700); }
function byHand(e) { const mine = self[e] > clock(); self[e] = 0; return room && !mine; }
const best = () => answers.filter((a) => a.got > clock() - 6e5).reduce((a, b) => (!a || b.trip < a.trip ? b : a), null) || { trip: 0, ahead: 0 };
async function compare() {
  const sent = clock(), n = (await call('GET', 'together/now')).now, got = clock();
  answers = [...answers.slice(-7), { got, trip: got - sent, ahead: n - (sent + (got - sent) / 2) }];
}
const named = (p) => ({ key: p.key, name: p.name, ms: p.ms });
const called = (who, l = []) => names[who] || (l.find((p) => p.who === who) || {}).name || 'Somebody';
function heard(v, more) {
  if (more) Object.assign(names, more);
  const a = (v.asks || [])[0];
  asked = room || !a ? null : a;
  $('ask').hidden = !asked;
  if (asked) { $('who').textContent = `${called(asked.from)} asks you to watch together`; $('me').value ||= kept('name') || ''; }
  const had = room;
  room = v.room;
  $('with').hidden = !room;
  if (!room) { if (had) { video.playbackRate = 1; $('said').textContent = ''; if (had.want && plays && video.paused) video.play().catch(() => {}); } return; }
  if (!had) { doneSaid = room.said.n; step = 0; compare().then(compare).then(compare).catch(() => {}); }
  const s = room.said, WORDS = { in: 'watches too', no: 'does not come', out: 'left', pause: 'paused', go: 'goes on', to: 'moved', title: 'chose another one' };
  if (s.n !== doneSaid && s.who !== me.who) { $('said').textContent = `${called(s.who, room.people)} ${WORDS[s.what] || ''}`; setTimeout(() => { $('said').textContent = ''; }, 3000); }
  doneSaid = s.n;
  if (!plays || plays.p.key !== room.title.key) {
    const p = all().find((x) => x.key === room.title.key);
    if (p) { step = 0; if (!plays || plays.p !== p) play(p, room.at / 1000); } else out();
  }
}
const tell = (what, b = {}) => { if (room) call('POST', `together/${room.id}/${what}`, b).then(heard, (e) => { if (e.why === 'room') heard({ asks: [] }); }); };
const out = () => { tell('out'); };
$('with').onclick = out;
$('yes').onclick = async () => {
  const a = asked, name = $('me').value.trim();
  if (!a) return;
  if (name) kept('name', name);
  try { if (name) await call('POST', 'guest/name', { name }); heard(await call('POST', `together/${a.room}/in`, {})); } catch (e) { $('ask').hidden = true; say(no(e)); }
};
$('no').onclick = () => { const a = asked; $('ask').hidden = true; if (a) call('POST', `together/${a.room}/no`, {}).catch(() => {}); };
video.addEventListener('pause', () => { if (byHand('pause') && !video.ended) tell('pause', { at: Math.round(video.currentTime * 1000) }); });
video.addEventListener('play', () => { if (byHand('play')) tell('go'); });
video.addEventListener('seeked', () => { if (byHand('seeked')) tell('to', { at: Math.round(video.currentTime * 1000) }); });
/// Four times a second as the room does.
setInterval(() => {
  if (!room || !plays || plays.p.key !== room.title.key) return;
  const loads = video.seeking || video.readyState < 3;
  if (!loads && jumped) { cost = (cost + Math.min(clock() - jumped, 5000)) / 2; jumped = 0; looks = []; }
  looks = [...looks.slice(-4), video.currentTime * 1000 - clock() * (video.paused ? 0 : 1)];
  const ms = [...looks].sort((a, b) => a - b)[looks.length >> 1] + clock() * (video.paused ? 0 : 1);
  const b = best(), m = { ms, step, plays: !video.paused, loads, speeds: true, fixing: video.playbackRate !== 1, cost };
  const [what, n] = follow(room, m, clock() + b.ahead);
  if (what === 'jump') { quiet('seeked'); step = room.step; jumped = clock(); looks = []; video.currentTime = n / 1000; if (!room.runs && !video.paused) { quiet('pause'); video.pause(); } }
  if (what === 'stand' && !video.paused) { quiet('pause'); looks = []; video.pause(); }
  if (what === 'play') { video.playbackRate = n / 100; if (video.paused) { quiet('play'); looks = []; video.play().catch(() => {}); } }
  const is = loads || what === 'jump' ? 'loading' : 'in';
  if (is !== told.is || step !== told.step || room.id !== told.room || clock() - told.at > 5000) {
    told = { is, step, room: room.id, at: clock() };
    tell('am', { is, at: Math.round(ms), step, trip: Math.round(b.trip) });
  }
}, 250);
setInterval(() => { if (room) compare().catch(() => {}); }, 60000);
async function listen() {
  for (let mark = 0; !over;) {
    try { const j = await call('GET', `guest/wait?together=${mark}`); mark = j.together.mark; heard(j.together, j.names); await sleep(100); } catch (e) { if (e.why === 'link') ends(); else await sleep(5000); }
  }
}

async function start() {
  try { await enter(); } catch (e) { $('name').textContent = 'LectusPlay'; say(no(e)); return; }
  show(); listen();
  const look = ['backdrop', 'primary'].find((l) => title.looks.includes(l));
  const at = look && await picture(title.id, look).catch(() => '');
  if (at) { $('wall').style.backgroundImage = `url(${at})`; $('wall').className = 'on'; }
}
start();
