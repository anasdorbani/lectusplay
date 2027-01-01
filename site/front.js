// The front page. No library, and nothing is asked from another place. What moves here only says where one is, or answers a press.
const all = (q, e = document) => [...e.querySelectorAll(q)], one = (q, e = document) => e.querySelector(q);
const on = document.documentElement.classList.contains('on');

// The stage: what the screen and the phone show in each part, as places in their lists of pictures
const pin = one('.pin'), scenes = all('.scene'), stops = all('.stop'), bigs = all('.big img'), hands = all('.hand img');
const SHOWN = [[0, 0], [1, 1], [2, 2], [2, 3], [3, 4]];
function stage(k) {
  pin.dataset.at = k;
  scenes.forEach((s, i) => { s.classList.toggle('now', i === k); s.classList.toggle('to-come', i > k); });
  bigs.forEach((p, i) => p.classList.toggle('now', i === SHOWN[k][0])); hands.forEach((p, i) => p.classList.toggle('now', i === SHOWN[k][1]));
}
stage(0);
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

// The app one uses now
const tabs = all('[role=tab]'), sides = tabs.map(t => document.getElementById(t.getAttribute('aria-controls')));
all('.vs').forEach(v => all('dl > div', v).forEach((d, i) => d.style.setProperty('--i', i)));
function pick(k, by) {
  tabs.forEach((t, i) => { t.setAttribute('aria-selected', i === k); t.tabIndex = i === k ? 0 : -1; sides[i].toggleAttribute('data-off', i !== k); sides[i].classList.toggle('come', by && i === k); });
  if (by) { const r = tabs[k].parentElement; r.scrollTo({ left: tabs[k].offsetLeft - (r.clientWidth - tabs[k].offsetWidth) / 2, behavior: on ? 'smooth' : 'instant' }); }
}
tabs.forEach((t, i) => {
  t.onclick = () => pick(i, true);
  t.onkeydown = e => { const to = { ArrowDown: i + 1, ArrowRight: i + 1, ArrowUp: i - 1, ArrowLeft: i - 1, Home: 0, End: tabs.length - 1 }[e.key]; if (to === undefined) return; e.preventDefault(); const k = (to + tabs.length) % tabs.length; pick(k, true); tabs[k].focus({ preventScroll: true }); };
});
pick(0);

// Everything else, in a row
const reel = one('.strip > ul'), cards = all('.strip > ul > li'), ways = all('.arrows button');
ways.forEach(b => b.onclick = () => {
  const edge = parseFloat(getComputedStyle(reel).paddingLeft), at = cards.map(c => c.offsetLeft - reel.offsetLeft - edge), x = reel.scrollLeft;
  reel.scrollTo({ left: b.dataset.by > 0 ? at.find(a => a > x + 8) ?? reel.scrollWidth : at.findLast(a => a < x - 8) ?? 0, behavior: on ? 'smooth' : 'instant' });
});
[cards[0], cards.at(-1)].forEach((c, i) => new IntersectionObserver(([e]) => ways[i].disabled = e.intersectionRatio > .98, { root: reel, threshold: [0, .98, 1] }).observe(c));
