// The front page. No library, and nothing is asked from another place. What moves here only says where one is, or answers a press.
const all = (q, e = document) => [...e.querySelectorAll(q)], one = (q, e = document) => e.querySelector(q);
const on = document.documentElement.classList.contains('on');

// The tour: the frame beside the words shows what the part in the middle of the screen is about
const parts = all('.parts article'), shots = all('.shots > div'), tabs = all('.frame nav a');
function stage(k) { [parts, shots, tabs].forEach(l => l.forEach((e, i) => e.classList.toggle('now', i === k))); tabs.forEach((a, i) => i === k ? a.setAttribute('aria-current', 'true') : a.removeAttribute('aria-current')); }
stage(0);
if (on) { const middle = new IntersectionObserver(l => l.forEach(e => { if (e.isIntersecting) stage(parts.indexOf(e.target)); }), { rootMargin: '-50% 0px -49% 0px' }); parts.forEach(s => middle.observe(s)); }

// The app in use: a page, what is chosen there, and for how long
const app = one('.demo'), halt = one('.halt'), FILMS = 4, ACTS = [['home', 0, 2600], ['home', 1, 1500], ['home', 2, 1500], ['home', 3, 1900], ['home', 3, 260, 1], ['runs', 3, 5200], ['home', 3, 1100], ['sport', 0, 3600], ['sport', 1, 2600], ['sport', 2, 2600]];
const walls = all('.walls img', app), pick = (l, i) => l.forEach((e, k) => { e.classList.toggle('now', k === i); e.classList.toggle('was', k < i); });
let act = 0, next = 0, seen = true;
function show([page, i, , press]) {
  const sport = page === 'sport', part = one(sport ? '.sport' : '.films', app);
  app.dataset.page = page; app.classList.toggle('press', !!press); part.style.setProperty('--f', i);
  pick(all('.words > div', part), i); pick(all('.row > *', part), i); pick(walls, i + (sport ? FILMS : 0));
  if (page === 'runs') one('.runs b', app).textContent = all('.films b', app)[i].textContent;
}
function go() { clearTimeout(next); next = setTimeout(() => { if (!document.hidden && seen) { act = (act + 1) % ACTS.length; show(ACTS[act]); } go(); }, ACTS[act][2]); }
if (on) { go(); halt.onclick = () => { const s = halt.getAttribute('aria-pressed') !== 'true'; halt.setAttribute('aria-pressed', s); app.classList.toggle('stands', s); s ? clearTimeout(next) : go(); }; }
if (on) new IntersectionObserver(([e]) => seen = e.isIntersecting).observe(app);

// A film goes on on the screen one presses. It goes to the phone once by itself, then it waits for a press.
const pass = one('.paths'), devs = all('.dev'), clock = one('.tells time'), where = one('[role=status]', pass);
let time = 48 * 60 + 12, tick = 0, chosen = false;
function play(b) {
  devs.forEach(d => d.setAttribute('aria-pressed', d === b)); all('.run', pass).forEach(r => r.classList.toggle('now', r.dataset.on === b.dataset.to));
  where.textContent = 'On the ' + (b.dataset.to === 'tv' ? 'TV' : b.dataset.to);
}
play(devs[0]); devs.forEach(b => b.onclick = () => { chosen = true; play(b); });
if (on) new IntersectionObserver(([e]) => {
  clearInterval(tick); pass.classList.toggle('rests', !e.isIntersecting);
  if (!e.isIntersecting) return;
  tick = setInterval(() => { time++; clock.textContent = Math.floor(time / 60) + ':' + String(time % 60).padStart(2, '0'); if (!chosen && time === 48 * 60 + 15) play(devs[1]); }, 1000);
}, { threshold: .6 }).observe(pass);

// The lines for each kind of computer
const kinds = all('.tabs button'), panes = all('.panes > div');
kinds.forEach((b, k) => b.onclick = () => { kinds.forEach((x, i) => x.setAttribute('aria-pressed', i === k)); panes.forEach((p, i) => p.classList.toggle('now', i === k)); });

// What the others ask for
const price = one('.price'), periods = all('.per button'), prices = all('.price dd');
const ask = b => {
  periods.forEach(p => p.setAttribute('aria-pressed', p === b));
  const n = prices.map(d => +d.dataset[b.dataset.per].slice(1)), most = Math.max(...n);
  prices.forEach((d, i) => { d.textContent = d.dataset[b.dataset.per]; d.parentElement.style.setProperty('--h', n[i] / most); });
};
periods.forEach(b => b.onclick = () => ask(b));
if (on) { const bill = new IntersectionObserver(([e]) => { if (e.isIntersecting) { price.classList.add('in'); bill.disconnect(); } }, { threshold: .35 }); bill.observe(price); }

// The table: our answers come one after the other
const duel = one('.duel'); all('.us .ic', duel).forEach((c, i) => c.style.setProperty('--i', i));
if (on) { const look = new IntersectionObserver(([e]) => { if (e.isIntersecting) { duel.classList.add('in'); look.disconnect(); } }, { rootMargin: '0px 0px -35% 0px' }); look.observe(duel); }

// Everything else, in a row
const reel = one('.strip > ul'), cards = all('.strip > ul > li'), ways = all('.arrows button');
ways.forEach(b => b.onclick = () => {
  const edge = parseFloat(getComputedStyle(reel).paddingLeft), at = cards.map(c => c.offsetLeft - reel.offsetLeft - edge), x = reel.scrollLeft;
  reel.scrollTo({ left: b.dataset.by > 0 ? at.find(a => a > x + 8) ?? reel.scrollWidth : at.findLast(a => a < x - 8) ?? 0, behavior: on ? 'smooth' : 'instant' });
});
[cards[0], cards.at(-1)].forEach((c, i) => new IntersectionObserver(([e]) => ways[i].disabled = e.intersectionRatio > .98, { root: reel, threshold: [0, .98, 1] }).observe(c));
