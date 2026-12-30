// The front page: the film in front lights the room, and the light changes on the way down. No library, nothing asked from another place.
const LIGHT = { carnival: ['#8B3DFF', '#24075E'], charade: ['#D93C72', '#4D0A28'], steps: ['#A87900', '#3A2802'], plan9: ['#2E6BF0', '#06184F'], phantom: ['#64801A', '#1E2904'], safety: ['#E0262F', '#4C0510'], general: ['#0B7086', '#042B38'],
  gulliver: ['#E0540A', '#641B02'], friday: ['#0B8568', '#04352B'], metropolis: ['#4F5BD5', '#12154F'], haunted: ['#B8432A', '#3A1006'], sam: ['#7C3AED', '#2E0C78'], noor: ['#D63B7C', '#4F0F2D'], alex: ['#0B857A', '#06352F'], kids: ['#D65F00', '#6E2300'] };
const all = (q, e = document) => [...e.querySelectorAll(q)], one = (q, e = document) => e.querySelector(q);
const on = document.documentElement.classList.contains('on'), clamp = (x, a = 0, b = 1) => Math.min(b, Math.max(a, x)), ease = x => x * x * (3 - 2 * x), part = (x, a, b) => ease(clamp((x - a) / (b - a)));
const room = one('.room'); let lit = '';
function light(name) {
  if (name === lit) return;
  lit = name; room.style.setProperty('--a', LIGHT[name][0]); room.style.setProperty('--b', LIGHT[name][1]);
}

// the wall of films: you sit in the middle of a cylinder
const start = one('.start'), wall = one('.films'), ring = one('.ring'), films = all('img', ring), n = films.length, bar = one('.console'), EVERY = 3400;
let at = 0, to = 0, came = on ? 0 : 1, last = 0, front = -1, going = 0, away = 0, held = null, rest = 0, stopped = !on, seen = true, turn = 0;
const mod = (x, m) => ((x % m) + m) % m;
function size() {
  const w = wall.clientWidth, h = wall.clientHeight, p = clamp(Math.min(w * .19, h * .86), 150, 330) + (w < 600 ? 34 : 0);
  ring.style.setProperty('--w', p + 'px'); size.p = p; size.h = h;
}
function draw(now) {
  going = 0;
  const dt = Math.min(50, now - last || 16); last = now;
  if (came < 1) came = Math.min(1, came + dt / 1700);
  if (!held) at += (to - at) * (1 - Math.exp(-dt / 170));
  if (Math.abs(to - at) < .002 && !held) at = to;
  const { p, h } = size, y = Math.max(p * .12, (h - p * 1.02) / 2 - p * .22), deep = p * (2.35 + away * 1.6);
  films.forEach((f, i) => {
    const o = mod(i - at + n / 2, n) - n / 2, far = Math.abs(o), mine = clamp(1 - far), e = 1 - Math.pow(1 - clamp(came * 2.1 - far * .22), 4);
    f.style.transform = `perspective(${p * 3.78}px) translateY(${y + (1 - e) * p * 2.6}px) translateZ(${deep}px) rotateY(${-o * 13.5}deg) translateZ(${-p * 4.83 + mine * p * .32}px) rotateX(${(1 - e) * -50}deg)`;
    f.style.visibility = far > 4.6 ? 'hidden' : ''; f.style.filter = far < .5 ? '' : 'brightness(.84)';
  });
  const m = mod(Math.round(at), n);
  if (m !== front) { front = m; one('b', bar).textContent = films[m].alt; one('span', bar).textContent = films[m].dataset.about; films.forEach((f, i) => f.classList.toggle('now', i === m)); start.dataset.room = films[m].dataset.room; if (here === start) light(start.dataset.room); }
  if (seen && (came < 1 || at !== to || held)) go();
}
const go = () => { if (!going) going = requestAnimationFrame(draw); };
const step = d => { to = Math.round(to) + d; last = performance.now(); go(); wait(); };
// until the next film: the line in the panel shows it
function wait() {
  clearTimeout(turn); const line = one('.run i', bar); line.style.animation = 'none'; void line.offsetWidth; line.style.animation = '';
  const quiet = stopped || !seen || document.hidden; bar.classList.toggle('off', quiet);
  if (!quiet) turn = setTimeout(() => held ? wait() : step(1), EVERY);
}
if (on) {
  wall.tabIndex = 0; bar.hidden = false; bar.style.setProperty('--every', EVERY + 'ms'); size(); wait();
  document.addEventListener('visibilitychange', wait);
  bar.onclick = e => {
    const b = e.target.closest('button'); if (!b) return;
    if (b.dataset.do !== 'stop') return step(b.dataset.do === 'next' ? 1 : -1);
    stopped = !stopped; b.classList.toggle('off', stopped); b.setAttribute('aria-label', stopped ? 'Move the films' : 'Stop the films'); wait();
  };
  wall.onkeydown = e => { const d = { ArrowRight: 1, ArrowLeft: -1 }[e.key]; if (d && e.target === wall) { e.preventDefault(); step(d); } };
  wall.onpointerdown = e => { if (e.target.closest('.console') || e.button) return; held = { x: e.clientX, at, id: e.pointerId, film: films.indexOf(e.target), v: 0, last: e.clientX, t: e.timeStamp }; wall.setPointerCapture(e.pointerId); };
  wall.onpointermove = e => { if (!held) return; held.v = (e.clientX - held.last) / Math.max(1, e.timeStamp - held.t); held.last = e.clientX; held.t = e.timeStamp; to = at = held.at - (e.clientX - held.x) / (size.p * .74); go(); };
  wall.onpointerup = wall.onpointercancel = e => {
    if (!held) return;
    const h = held, moved = Math.abs(e.clientX - h.x) > 6; held = null; wait();
    if (moved) to = Math.round(at - clamp(h.v * 1.6, -3, 3)); else if (h.film >= 0 && e.type === 'pointerup') to = Math.round(at) + Math.round(mod(h.film - Math.round(at) + n / 2, n) - n / 2);
    last = performance.now(); go();
  };
  films.forEach(f => f.draggable = false);
  new IntersectionObserver(([x]) => { seen = x.isIntersecting; wait(); if (seen) { last = performance.now(); go(); } }).observe(wall);
}

// the scenes: how far one has scrolled into each of them moves what is in it
const rooms = all('main > [data-room]'), live = one('.live'), once = one('.once'), goes = one('.goes'); let here = start, asked = 0;
const pick = (l, k) => l.forEach((e, i) => { e.classList.toggle('now', i === k); e.classList.toggle('past', i < k); });
// the pieces of the screen that stand out of it, for each of the four pictures: left, top, width, height in percent, and how far
const CUTS = [[[8, 1, 16.6, 97, 90], [25, 1, 24.5, 97, 170], [51.5, 53, 32, 19, 250]], [[8, 1, 29, 97, 110], [8, 71.5, 28.8, 8.4, 200], [41, 53, 43, 33, 260]], [[8, 1, 36, 26, 230], [8, 38, 87.5, 60, 100], [25, 82.5, 52.4, 7.6, 190]], [[4, 60, 60, 21, 210], [4, 84, 92, 12, 130], [86, 3, 11, 11, 170]]];
const screen = one('.screen'), cuts = all('.cut'); let apart = -1;
function cut(k) {
  if (k === apart) return;
  apart = k;
  cuts.forEach((c, i) => { const [l, t, w, h, z] = CUTS[k][i], y = { '--shot': `url("${new URL(all('.screen img')[k].currentSrc || all('.screen img')[k].src).href}")`, '--l': l + '%', '--t': t + '%', '--w': w + '%', '--h': h + '%', '--wn': w / 100, '--bx': l / (100 - w) * 100 + '%', '--by': t / (100 - h) * 100 + '%', '--z': z + 'px' }; for (const q in y) c.style.setProperty(q, y[q]); });
}
if (on) one('.live').onpointermove = e => { if (e.pointerType === 'mouse') { screen.style.setProperty('--mx', (e.clientX / innerWidth * 2 - 1).toFixed(3)); screen.style.setProperty('--my', (e.clientY / innerHeight * 2 - 1).toFixed(3)); } };
const shots = all('.screen img', live), steps = all('li', live), mess = all('.mess li', once), nine = [[-.37, -.25, -7], [.34, -.29, 5], [-.33, .03, 4], [.38, .0, -7], [-.4, .3, 7], [.35, .28, -4], [0, .36, 3]], times = all('h2 span', goes), devices = all('.stage > div:not(.way)', goes), clock = one('.way b'), marks = all('.way span'), gone = one('.way .run i');
all('.kinds li', once).forEach((e, i) => e.style.setProperty('--i', i));
function scenes() {
  asked = 0;
  const h = innerHeight, mid = h * .55;
  let now = rooms[0];
  for (const r of rooms) if (r.getBoundingClientRect().top < mid) now = r;
  here = now; light(now === people ? chosen.dataset.room : now.dataset.room);
  if (!on) return;
  const how = e => { const b = e.getBoundingClientRect(); return b.top > h * 1.2 || b.bottom < -h * .2 ? null : { p: clamp(-b.top / (b.height - h)), top: b.top }; };
  const s = clamp(scrollY / h); if (s !== away && s < 1) { away = s; if (seen) go(); }
  let x = how(live);
  if (x) { const k = Math.min(3, Math.floor(x.p * 4)), q = x.p * 4 - k, open = k === 3 ? 1 - part(q, .1, .5) : k ? Math.sin(Math.PI * clamp(q * 1.15)) * .8 : .25 + .75 * (1 - part(q, .5, 1)); pick(shots, k); pick(steps, k); cut(k); live.style.setProperty('--open', open.toFixed(3)); }
  if (x = how(once)) {
    const W = once.clientWidth, g = part(x.p, .12, .66), big = part(x.p, .4, .64), small = W < 700;
    mess.forEach((e, i) => { const [a, b, r] = small ? [i % 2 ? .13 : -.13, -.27 + i * .095, nine[i][2] / 2] : nine[i], q = part(x.p, .1 + i * .022, .5 + i * .022), k = 1 - q; e.style.transform = `translate(-50%, -50%) translate(${a * (small ? W : Math.min(W, 1500)) * k}px, ${b * h * k}px) rotate(${r * k + q * r * 6}deg) scale(${1 - q * .55})`; e.style.opacity = 1 - part(q, .72, 1); });
    once.style.setProperty('--big', big.toFixed(3)); once.style.setProperty('--side', part(x.p, .66, .8).toFixed(3)); pick(all('h2 span', once), g > .55 ? 1 : 0); once.classList.toggle('out', x.p > .73);
  }
  if (x = how(goes)) {
    const a = part(x.p, .24, .42), b = part(x.p, .6, .78), w = devices.map(d => d.offsetWidth);
    const set = (d, s, o) => { d.style.setProperty('--s', s.toFixed(4)); d.style.setProperty('--o', o.toFixed(3)); };
    set(devices[0], 1 + (w[1] / w[0] - 1) * a, 1 - part(a, .5, 1)); set(devices[1], b > 0 ? 1 + (w[2] / w[1] - 1) * b : w[0] / w[1] + (1 - w[0] / w[1]) * a, part(a, .15, .6) * (1 - part(b, .5, 1))); set(devices[2], w[1] / w[2] + (1 - w[1] / w[2]) * b, part(b, .15, .6));
    const k = b > .5 ? 2 : a > .5 ? 1 : 0; pick(times, k); pick(marks, k); gone.style.transform = `scaleX(${(a + b) / 2})`; clock.textContent = '38:' + String(7 + Math.round(a * 5)).padStart(2, '0');
  }
}
const ask = () => { if (!asked) asked = requestAnimationFrame(scenes); };
addEventListener('scroll', ask, { passive: true });
addEventListener('resize', () => { if (on) { size(); go(); } ask(); });
steps.forEach((e, i) => one('button', e).onclick = () => { if (on) scrollTo({ top: live.offsetTop + (live.offsetHeight - innerHeight) * (i + .5) / 4 }); else shots.forEach((s, k) => s.style.visibility = k === i ? 'visible' : 'hidden'); });

// the people: the room takes the colour of the one you choose
const people = one('.people'), faces = all('.faces button'); let chosen = faces[1];
const theirs = one('.theirs'), alt = Object.fromEntries(films.map(f => [f.dataset.room, f.alt]));
faces.forEach(f => {
  const choose = () => {
    if (chosen === f) return;
    chosen = f; faces.forEach(x => x === f ? x.setAttribute('aria-pressed', 'true') : x.removeAttribute('aria-pressed')); if (here === people) light(f.dataset.room);
    f.dataset.films.split(',').forEach((k, i) => { const m = all('.row img', theirs)[i]; m.src = `pictures/film-${k}.webp`; m.alt = alt[k]; m.classList.remove('swap'); void m.offsetWidth; m.style.animationDelay = i * 70 + 'ms'; m.classList.add('swap'); });
    one('b', theirs).textContent = one('span', f).textContent; one('.time span', theirs).textContent = f.dataset.time; one('svg', theirs).style.setProperty('--left', f.dataset.left);
    one('ul', theirs).replaceChildren(...f.dataset.can.split(',').map(t => Object.assign(document.createElement('li'), { textContent: t })));
  };
  f.onclick = choose; f.onpointerenter = e => { if (e.pointerType === 'mouse') choose(); };
});

// the remote: it really moves the shelf beside it
const remote = one('.remote'), shelf = one('.shelf > div:not(.now-on)'), covers = all('img', shelf), called = one('.name'), glow = one('.glow'); let cover = 0;
function press(d) {
  const b = one(`[data-go="${d}"]`); b.classList.remove('hit'); void b.offsetWidth; b.classList.add('hit');
  if (!d) { const c = covers[cover]; c.classList.remove('play'); void c.offsetWidth; c.classList.add('play'); shelf.parentElement.classList.add('playing'); return; }
  cover = clamp(cover + d, 0, covers.length - 1); show();
}
function show() {
  pick(covers, cover); called.textContent = covers[cover].alt; one('.about').textContent = covers[cover].dataset.about; glow.src = covers[cover].src; shelf.parentElement.classList.remove('playing'); remote.dataset.room = covers[cover].dataset.room; if (here === remote) light(remote.dataset.room);
  shelf.style.transform = `translateX(${-Math.min(covers[cover].offsetLeft - covers[0].offsetLeft, Math.max(0, shelf.offsetWidth - shelf.parentElement.clientWidth))}px)`;
}
let touched = false;
all('.hand button').forEach(b => b.onclick = () => { touched = true; press(+b.dataset.go); });
show();

// the addresses of a service: again and again, the fastest wins
const racers = all('.race li');
function race() {
  const ms = racers.map(() => 24 + Math.round(Math.random() ** 2 * 190)), best = ms.indexOf(Math.min(...ms));
  racers.forEach((r, i) => { r.classList.toggle('won', i === best); one('b', r).textContent = ms[i] + ' ms'; r.style.setProperty('--ms', clamp(ms[i] / 220, .08)); });
}
// a phone asks, and is let in
const join = one('.join'), done = one('.done');
one('button', join).onclick = () => { join.classList.add('yes'); done.textContent = 'Your phone is connected'; setTimeout(() => { join.classList.remove('yes'); done.textContent = ''; one('strong', join).textContent = 10 + Math.floor(Math.random() * 90); }, 3200); };
if (!on) one('button', join).onclick = () => { done.textContent = ''; one('button', join).textContent = 'Your phone is connected'; };

// the small things
const four = one('.four'), many = one('.many button'), dice = one('.dice'), tones = one('.tones .demo'), bell = one('.bell button'), wind = one('.wind');
many.onclick = () => { const f = four.classList.toggle('on-four'); many.setAttribute('aria-pressed', f); many.textContent = f ? '2 at once' : '4 at once'; };
one('button', dice).onclick = e => { const b = one('.ic', dice), m = one('img', dice); let f; do f = films[Math.floor(Math.random() * n)]; while (f.alt === m.alt); for (const [x, c] of [[b, 'roll'], [m, 'flip']]) { x.classList.remove(c); void x.getBoundingClientRect(); x.classList.add(c); } m.src = f.src; m.alt = f.alt; };
[['Purple', 'sam'], ['Blue', 'plan9'], ['Teal', 'general'], ['Green', 'phantom'], ['Gold', 'steps'], ['Orange', 'kids'], ['Red', 'safety'], ['Pink', 'charade']].forEach(([name, r]) => {
  const b = document.createElement('button'); b.type = 'button'; b.style.setProperty('--c', LIGHT[r][0]); b.setAttribute('aria-label', name); b.setAttribute('aria-pressed', r === 'general');
  b.onclick = () => { all('button', tones).forEach(x => x.setAttribute('aria-pressed', x === b)); one('.more').dataset.room = r; light(r); }; tones.append(b);
});
one('.words-on input').oninput = e => one('.words-on .demo p').style.fontSize = e.target.value + 'px';
const back = v => { one('b', wind).textContent = v < 60 ? `-${60 - v} min` : 'Live'; one('.run i', wind).style.transform = `scaleX(${v / 60})`; }; one('input', wind).oninput = e => back(+e.target.value); back(60);
bell.onclick = () => { const o = bell.getAttribute('aria-pressed') !== 'true'; bell.setAttribute('aria-pressed', o); one('span', bell).textContent = o ? 'We will tell you' : 'Tell me'; bell.classList.remove('ring-it'); void bell.offsetWidth; if (o) bell.classList.add('ring-it'); };

// what comes into view, comes in; and what works by itself only does while it is there
if (on) {
  const look = new IntersectionObserver(l => l.forEach(x => {
    if (!x.isIntersecting) return;
    look.unobserve(x.target); x.target.classList.add('in');
    if (x.target === shelf.parentElement) [1, 1, 0].forEach((d, i) => setTimeout(() => touched || press(d), 1100 + i * 800));
  }), { threshold: .18 });
  for (const q of ['.bring article', '.facts article', '.faces button', '.theirs', '.shelf', '.hand', '.more article', '.sofa']) all(q).forEach((e, i) => { e.classList.add('see'); e.style.setProperty('--i', i % 5); look.observe(e); });
  const works = new IntersectionObserver(l => l.forEach(x => x.target.classList.toggle('rest', !x.isIntersecting)), { rootMargin: '80px' }); all('article').forEach(e => works.observe(e));
  setInterval(() => { if (!document.hidden && one('.race.in:not(.rest)')) race(); }, 1900);
}
const sofa = one('.sofa'); sofa.onclick = () => { sofa.classList.remove('again'); void sofa.offsetWidth; sofa.classList.add('again'); };
scenes(); if (on) go();
