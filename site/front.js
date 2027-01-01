// The front page. No library, and nothing is asked from another place. What moves here only says where one is, or answers a press.
const all = (q, e = document) => [...e.querySelectorAll(q)], one = (q, e = document) => e.querySelector(q);
const on = document.documentElement.classList.contains('on');

// The stage: what the screen and the phone show in each part, as places in their lists of pictures
const pin = one('.pin'), scenes = all('.scene'), stops = all('.stop'), bigs = all('.big img'), hands = all('.hand img');
const SHOWN = [[0, 0], [0, 0], [1, 1], [1, 2], [2, 3]];
function stage(k) {
  pin.dataset.at = k;
  scenes.forEach((s, i) => { s.classList.toggle('now', i === k); s.classList.toggle('to-come', i > k); });
  bigs.forEach((p, i) => p.classList.toggle('now', i === SHOWN[k][0])); hands.forEach((p, i) => p.classList.toggle('now', i === SHOWN[k][1]));
}
stage(0);

// The app in use: a page, what is chosen there, and for how long
const app = one('.demo'), halt = one('.halt'), FILMS = 4, ACTS = [['home', 0, 2600], ['home', 1, 1500], ['home', 2, 1500], ['home', 3, 1900], ['home', 3, 260, 1], ['runs', 3, 5200], ['home', 3, 1100], ['sport', 0, 3600], ['sport', 1, 2600], ['sport', 2, 2600]];
const walls = all('.walls img', app), glows = all('.glows i'), pick = (l, i) => l.forEach((e, k) => { e.classList.toggle('now', k === i); e.classList.toggle('was', k < i); });
let act = 0, next = 0;
function show([page, i, , press]) {
  const sport = page === 'sport', part = one(sport ? '.sport' : '.films', app);
  app.dataset.page = page; app.classList.toggle('press', !!press); part.style.setProperty('--f', i);
  pick(all('.words > div', part), i); pick(all('.row > *', part), i); pick(walls, i + (sport ? FILMS : 0)); pick(glows, i + (sport ? FILMS : 0));
  if (page === 'runs') one('.runs b', app).textContent = all('.films b', app)[i].textContent;
}
function go() { clearTimeout(next); next = setTimeout(() => { if (!document.hidden && pin.dataset.at === '0') { act = (act + 1) % ACTS.length; show(ACTS[act]); } go(); }, ACTS[act][2]); }
if (on) { go(); halt.onclick = () => { const s = halt.getAttribute('aria-pressed') !== 'true'; halt.setAttribute('aria-pressed', s); app.classList.toggle('stands', s); s ? clearTimeout(next) : go(); }; }
if (on) {
  const middle = new IntersectionObserver(l => l.forEach(e => { if (e.isIntersecting) stage(stops.indexOf(e.target)); }), { rootMargin: '-50% 0px -49% 0px' });
  stops.forEach(s => middle.observe(s));
  scenes[0].addEventListener('focusin', () => { if (pin.dataset.at !== '0') stops[0].scrollIntoView(); });
}

// What the others ask for
const price = one('.price'), periods = all('.per button'), prices = all('.price dd');
const ask = b => {
  periods.forEach(p => p.setAttribute('aria-pressed', p === b));
  const n = prices.map(d => +d.dataset[b.dataset.per].slice(1)), most = Math.max(...n);
  prices.forEach((d, i) => { d.textContent = d.dataset[b.dataset.per]; d.parentElement.style.setProperty('--h', n[i] / most); });
};
periods.forEach(b => b.onclick = () => ask(b));
if (on) { const seen = new IntersectionObserver(([e]) => { if (e.isIntersecting) { price.classList.add('in'); seen.disconnect(); } }, { threshold: .35 }); seen.observe(price); }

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
