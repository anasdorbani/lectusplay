// The front page: the film in front throws its light, and what moves follows the hand or the scrolling. No library, nothing asked from another place.
const LIGHT = { carnival: '#8B3DFF', charade: '#E0457B', steps: '#C99A06', plan9: '#2E6BF0', phantom: '#7A9A1E', safety: '#E0262F', general: '#1295B0', gulliver: '#EB5E0B', friday: '#0E9A78', metropolis: '#4F5BD5', haunted: '#C04A2C' };
const COLOURS = [['Purple', '#7C3AED'], ['Blue', '#2563EB'], ['Teal', '#0B7086'], ['Green', '#53700F'], ['Gold', '#8F6700'], ['Orange', '#BD5200'], ['Red', '#D0232B'], ['Pink', '#CB2D63']];
const all = (q, e = document) => [...e.querySelectorAll(q)], one = (q, e = document) => e.querySelector(q);
const on = document.documentElement.classList.contains('on'), clamp = (x, a = 0, b = 1) => Math.min(b, Math.max(a, x)), ease = x => x * x * (3 - 2 * x), part = (x, a, b) => ease(clamp((x - a) / (b - a)));
const pick = (l, k) => l.forEach((e, i) => { e.classList.toggle('now', i === k); e.classList.toggle('past', i < k); });
const again = (e, c) => { e.classList.remove(c); void e.getBoundingClientRect(); e.classList.add(c); };

// the wall of films: you sit in the middle of a cylinder. A spring moves it, so it can be caught at any moment, and it goes on with the speed of the hand
const start = one('.start'), wall = one('.films'), ring = one('.ring'), films = all('img', ring), n = films.length, bar = one('.console'), stop = one("[data-do=stop]");
let at = 0, speed = 0, to = 0, damp = 1, came = 0, last = 0, front = -1, going = 0, held = null, stopped = !on, seen = true, turn = 0, p = 200, tall = 300;
const mod = (x, m) => ((x % m) + m) % m;
function size() { const w = wall.clientWidth; tall = wall.clientHeight; p = clamp(Math.min(Math.max(w * .17, Math.min(tall * .38, w * .48)), tall * .78), 150, 300); ring.style.setProperty('--w', p + 'px'); }
function draw(now) {
  going = 0;
  let dt = Math.min(.05, (now - last) / 1000 || .016); last = now; came = Math.min(1, came + dt / 1.1);
  if (!held) for (const w = 2 * Math.PI / .5; dt > 0; dt -= .004) { const h = Math.min(.004, dt); speed += (w * w * (to - at) - 2 * damp * w * speed) * h; at += speed * h; }
  if (!held && Math.abs(to - at) < .001 && Math.abs(speed) < .01) { at = to; speed = 0; }
  const y = Math.max(p * .1, (tall - 76 - p * 1.62) / 2);
  films.forEach((f, i) => {
    const o = mod(i - at + n / 2, n) - n / 2, far = Math.abs(o), e = ease(clamp(came * 1.8 - far * .16));
    f.style.transform = `perspective(${p * 3.78}px) translateY(${y + (1 - e) * p * .35}px) translateZ(${p * 2.35}px) rotateY(${-o * 13.5}deg) translateZ(${-p * 4.83 + clamp(1 - far) * p * .18}px)`;
    f.style.opacity = far > 4.6 ? 0 : e; f.style.filter = far < .02 ? '' : `brightness(${(1 - .34 * clamp(far) - .06 * far).toFixed(2)})`;
  });
  const m = mod(Math.round(at), n);
  if (m !== front) { front = m; one('b', bar).textContent = films[m].alt; one('span', bar).textContent = films[m].dataset.about; pick(films, m); one('.pool', start).style.setProperty('--a', LIGHT[films[m].dataset.room]); }
  if (seen && (came < 1 || at !== to || held)) go();
}
const go = () => { if (!going) going = requestAnimationFrame(draw); }, wake = () => { if (!going) last = performance.now(); go(); };
const step = d => { to = Math.round(to) + d; damp = 1; wake(); };
// it moves by itself until somebody takes it in hand; then it is theirs
function wait() { clearTimeout(turn); if (!stopped && seen && !document.hidden) turn = setTimeout(() => { step(1); wait(); }, 5000); }
function rest(off = true) { stopped = off; stop.classList.toggle('off', off); stop.setAttribute('aria-label', off ? 'Move the films' : 'Stop the films'); wait(); }
if (on) {
  wall.tabIndex = 0; bar.hidden = false; size(); wait(); document.addEventListener('visibilitychange', wait); films.forEach(f => f.draggable = false);
  bar.onclick = e => { const d = e.target.closest('button')?.dataset.do; if (d === 'stop') { rest(!stopped); if (!stopped) step(1); } else if (d) { rest(); step(d === 'next' ? 1 : -1); } };
  wall.onkeydown = e => { const d = { ArrowRight: 1, ArrowLeft: -1 }[e.key]; if (d && e.target === wall) { e.preventDefault(); rest(); step(d); } };
  wall.onpointerdown = e => { if (e.target.closest('.console') || e.button) return; held = { x: e.clientX, at, film: films.indexOf(e.target), trail: [[e.timeStamp, e.clientX]] }; speed = 0; to = at; wall.setPointerCapture(e.pointerId); wake(); };
  wall.onpointermove = e => { if (!held) return; held.trail.push([e.timeStamp, e.clientX]); held.trail = held.trail.filter(x => e.timeStamp - x[0] < 90); at = held.at - (e.clientX - held.x) / (p * .8); };
  wall.onpointerup = wall.onpointercancel = e => {
    if (!held) return;
    const h = held, [t, x] = h.trail[0], moved = Math.abs(e.clientX - h.x) > 8; held = null; rest();
    if (moved) { speed = clamp(-(e.clientX - x) / Math.max(8, e.timeStamp - t) * 1000 / (p * .8), -14, 14); damp = Math.abs(speed) > 1 ? .82 : 1; to = Math.round(at + speed * .2); }   // where the throw would end, then the nearest film
    else { to = Math.round(at); if (h.film >= 0 && e.type === 'pointerup') to += Math.round(mod(h.film - to + n / 2, n) - n / 2); damp = 1; }
    wake();
  };
  new IntersectionObserver(([x]) => { seen = x.isIntersecting; wait(); if (seen) wake(); }).observe(wall);
}

// the scenes: how far one has scrolled into each of them moves what is in it
const live = one('.live'), once = one('.once'), goes = one('.goes'), cam = one('.cam'), shots = all('img', cam), steps = all('li', live), mess = all('.mess li', once), names = all('h2 span', once), times = all('h2 span', goes), devices = all('.stage > div:not(.way)', goes), clock = one('.way b'), marks = all('.way span'), lines = all('.way > i > i');
const PLACE = [[-.37, -.2, -3], [.34, -.24, 3], [-.33, .06, 2], [.37, .03, -3], [-.38, .3, 3], [.35, .27, -2], [0, .36, 1]];
// how near the camera goes, and to where: it looks at what one is doing
const LOOK = [[1.55, 0, .3], [1.5, 0, .85], [1.36, .12, 1], [1, .4, 0]]; let looks = -1, asked = 0;
function look(k, sure) {
  if (k === looks && !sure) return;
  looks = k; pick(shots, k); pick(steps, k); steps.forEach((s, i) => i === k ? one('button', s).setAttribute('aria-current', 'step') : one('button', s).removeAttribute('aria-current'));
  const [z, x, y] = LOOK[k], f = cam.parentElement; cam.style.transform = `translate(${-(z * cam.offsetWidth - f.clientWidth) * x}px, ${-(z * cam.offsetHeight - f.clientHeight) * y}px) scale(${z})`;
}
function scenes() {
  asked = 0;
  const top = parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--bar')), h = innerHeight - top;
  const how = e => { const b = e.getBoundingClientRect(); return b.top > h * 1.4 || b.bottom < -h * .2 ? null : clamp((top - b.top) / (b.height - h)); };
  let x = how(live); if (x !== null) look(Math.min(3, Math.floor(x * 4)));
  if ((x = how(once)) !== null) {
    const W = once.clientWidth, small = W < 700;
    mess.forEach((e, i) => { const [a, b, r] = small ? [i % 2 ? .12 : -.12, -.24 + i * .09, PLACE[i][2] / 2] : PLACE[i], q = part(x, .08 + i * .02, .5 + i * .02), k = 1 - q; e.style.transform = `translate(-50%, -50%) translate(${a * (small ? W : Math.min(W, 1400)) * k}px, ${b * h * k}px) rotate(${r * k}deg) scale(${1 - q * .4})`; e.style.opacity = 1 - part(q, .7, 1); });
    once.style.setProperty('--big', part(x, .4, .62).toFixed(3)); once.style.setProperty('--side', part(x, .64, .82).toFixed(3)); pick(names, x > .42 ? 1 : 0);
  }
  if ((x = how(goes)) !== null) {
    const a = part(x, .24, .42), b = part(x, .6, .78), w = devices.map(d => d.offsetWidth), set = (d, s, o) => { d.style.setProperty('--s', s.toFixed(4)); d.style.setProperty('--o', o.toFixed(3)); };
    set(devices[0], 1 + (w[1] / w[0] - 1) * a, 1 - part(a, .5, 1)); set(devices[1], b > 0 ? 1 + (w[2] / w[1] - 1) * b : w[0] / w[1] + (1 - w[0] / w[1]) * a, part(a, .15, .6) * (1 - part(b, .5, 1))); set(devices[2], w[1] / w[2] + (1 - w[1] / w[2]) * b, part(b, .15, .6));
    const k = b > .5 ? 2 : a > .5 ? 1 : 0; pick(times, k); pick(marks, k); lines[0].style.transform = `scaleX(${a})`; lines[1].style.transform = `scaleX(${b})`; clock.textContent = '38:' + String(7 + Math.round(a * 5)).padStart(2, '0');
  }
}
if (on) {
  const ask = () => { if (!asked) asked = requestAnimationFrame(scenes); }; scenes();
  const near = new Set, watch = new IntersectionObserver(l => { l.forEach(x => near[x.isIntersecting ? 'add' : 'delete'](x.target)); ask(); }, { rootMargin: '20%' }); [live, once, goes].forEach(e => watch.observe(e));
  addEventListener('scroll', () => { if (near.size) ask(); }, { passive: true });
  addEventListener('resize', () => { size(); wake(); look(Math.max(0, looks), true); ask(); });
}
steps.forEach((e, i) => one('button', e).onclick = () => { if (on) scrollTo({ top: live.offsetTop - 60 + (live.offsetHeight - innerHeight + 60) * (i + .5) / 4 }); else { pick(steps, i); shots.forEach((s, k) => s.style.visibility = k === i ? 'visible' : 'hidden'); } });

// the people: what is theirs
const theirs = one('.theirs'), titles = Object.fromEntries(films.map(f => [f.dataset.room, f.alt])), faces = all('.faces button'); let chosen = faces[1];
faces.forEach(f => f.onclick = () => {
  if (chosen === f) return;
  chosen = f; faces.forEach(x => x === f ? x.setAttribute('aria-pressed', 'true') : x.removeAttribute('aria-pressed'));
  f.dataset.films.split(',').forEach((k, i) => { const m = all('.row img', theirs)[i]; m.src = `pictures/film-${k}.webp`; m.alt = titles[k]; m.style.animationDelay = i * 50 + 'ms'; again(m, 'swap'); });
  one('h3', theirs).textContent = one('span', f).textContent; one('.time', theirs).textContent = f.dataset.time; one('.can', theirs).textContent = f.dataset.say; one('.run', theirs).hidden = !f.dataset.left; one('.run i', theirs).style.transform = `scaleX(${f.dataset.left || 1})`;
});

// the remote: it really moves the shelf beside it
const shelf = one('.shelf > div:not(.now-on)'), covers = all('img', shelf), glow = one('.glow'); let cover = 0, touched = false;
function press(d) {
  const b = one(`[data-go="${d}"]`); b.classList.add('hit'); setTimeout(() => b.classList.remove('hit'), 140);
  if (!d) return shelf.parentElement.classList.add('playing');
  cover = clamp(cover + d, 0, covers.length - 1); show();
}
function show() {
  const c = covers[cover]; pick(covers, cover); one('.name').textContent = c.alt; one('.about').textContent = c.dataset.about; glow.src = c.src; shelf.parentElement.classList.remove('playing');
  shelf.style.transform = `translateX(${-Math.min(c.offsetLeft - covers[0].offsetLeft, Math.max(0, shelf.offsetWidth - shelf.parentElement.clientWidth))}px)`;
}
all('.hand button').forEach(b => b.onclick = () => { touched = true; press(+b.dataset.go); }); show();

// a phone asks, and is let in
const join = one('.join'), said = one('.done');
one('button', join).onclick = () => { if (!on) return one('button', join).textContent = 'Your phone is connected'; join.classList.add('yes'); said.textContent = 'Your phone is connected'; setTimeout(() => { join.classList.remove('yes'); one('strong', join).textContent = 10 + Math.floor(Math.random() * 90); setTimeout(() => said.textContent = '', 400); }, 3600); };

// the small things
const four = one('.four'), many = one('.many button'), dice = one('.dice'), jumps = one('.jumps .demo');
many.onclick = () => { const f = four.classList.toggle('on-four'); many.setAttribute('aria-pressed', f); many.textContent = f ? 'Show two' : 'Show four'; };
one('button', jumps).onclick = () => { jumps.classList.add('past'); setTimeout(() => jumps.classList.remove('past'), 3200); };
one('.words-on input').oninput = e => one('.words-on .demo p').style.fontSize = e.target.value + 'px';
one('button', dice).onclick = () => { const m = one('img', dice); let f; do f = films[Math.floor(Math.random() * n)]; while (f.alt === m.alt); again(one('.ic', dice), 'roll'); again(m, 'swap'); m.src = f.src; m.alt = f.alt; };
COLOURS.forEach(([name, c]) => { const b = document.createElement('button'); b.type = 'button'; b.style.setProperty('--c', c); b.setAttribute('aria-label', name); b.setAttribute('aria-pressed', name === 'Purple'); b.onclick = () => { all('.tones button').forEach(x => x.setAttribute('aria-pressed', x === b)); document.documentElement.style.setProperty('--purple', c); }; one('.tones .demo').append(b); });

// what comes into view, comes in, once
if (on) {
  all('.race li').forEach((e, i) => e.style.setProperty('--k', i));
  const look = new IntersectionObserver(l => l.forEach(x => {
    if (!x.isIntersecting) return;
    look.unobserve(x.target); x.target.classList.add('in');
    if (x.target === shelf.parentElement) [1, 1, 0].forEach((d, i) => setTimeout(() => touched || press(d), 1000 + i * 800));
  }), { threshold: .2 });
  for (const q of ['.bring article', '.home p', '.faces button', '.theirs', '.shelf', '.hand', '.more article', '.sofa, .end h2, .end .btn']) all(q).forEach((e, i) => { e.classList.add('see'); e.style.setProperty('--i', i % 5); look.observe(e); });
}
