// The front page. Everything here answers a press; what shows itself does so once. No library, nothing asked from another place.
const LIGHT = { carnival: '#8B3DFF', charade: '#E0457B', steps: '#C99A06', plan9: '#2E6BF0', phantom: '#7A9A1E', safety: '#E0262F', general: '#1295B0', gulliver: '#EB5E0B', friday: '#0E9A78', metropolis: '#4F5BD5', haunted: '#C04A2C' };
const all = (q, e = document) => [...e.querySelectorAll(q)], one = (q, e = document) => e.querySelector(q);
const on = document.documentElement.classList.contains('on');
const again = e => { e.classList.remove('swap'); void e.offsetWidth; e.classList.add('swap'); };
const press = (l, k, what = 'aria-pressed') => l.forEach(e => e.setAttribute(what, e === k));

// Home of the app: what is chosen fills the page, throws its light, and is on the phone too
const start = one('.start'), rows = all('[data-row]').map(r => all('button', r)), titles = rows.flat(); let touched = false;
function choose(b) {
  const d = b.dataset, wide = !!d.scene, src = `pictures/${wide ? 'scene-' + d.scene : 'film-' + d.film}.webp`;
  press(titles, b); titles.forEach(t => t.tabIndex = t === b ? 0 : -1); start.style.setProperty('--a', wide ? d.light : LIGHT[d.film]);
  for (const [q, t] of [['.name', d.name], ['.when', d.when], ['.story', d.story]]) all(`.set ${q}`).forEach(e => e.textContent = t);
  one('.mobile .when').textContent = d.short;
  all('.art, .mobile img').forEach(i => { i.src = src; again(i); }); one('.art').classList.toggle('wide', wide); again(one('.about'));
  const r = b.parentElement; if (r.scrollWidth > r.clientWidth) r.scrollTo({ left: b.offsetLeft - r.offsetLeft - (r.clientWidth - b.offsetWidth) / 2, behavior: on ? 'smooth' : 'instant' });
}
titles.forEach(b => { b.onclick = () => { touched = true; choose(b); }; b.tabIndex = b.getAttribute('aria-pressed') === 'true' ? 0 : -1; });
one('.tele').onkeydown = e => {
  const y = rows.findIndex(r => r.includes(document.activeElement)), way = { ArrowRight: [1, 0], ArrowLeft: [-1, 0], ArrowDown: [0, 1], ArrowUp: [0, -1] }[e.key]; if (y < 0 || !way) return;
  const row = rows[y + way[1]] || rows[y], x = rows[y].indexOf(document.activeElement), to = way[1] ? row[Math.min(row.length - 1, Math.round(x * (row.length - 1) / (rows[y].length - 1)))] : row[x + way[0]];
  e.preventDefault(); if (to) { touched = true; to.focus({ preventScroll: true }); choose(to); }
};
if (on) [[1500, 1], [3300, 2], [5300, 8]].forEach(([t, k]) => setTimeout(() => { if (!touched && scrollY < innerHeight / 2) choose(titles[k]); }, t));

// what one has
const tabs = all('[role=tab]'), ways = tabs.map(t => document.getElementById(t.getAttribute('aria-controls')));
function tab(k, focus) { press(tabs, tabs[k], 'aria-selected'); tabs.forEach((t, i) => { t.tabIndex = i === k ? 0 : -1; ways[i].hidden = i !== k; }); again(ways[k]); if (focus) { tabs[k].focus(); tabs[k].scrollIntoView({ block: 'nearest', inline: 'center' }); } }
tabs.forEach((t, i) => { t.onclick = () => tab(i); t.onkeydown = e => { const d = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[e.key]; if (d) { e.preventDefault(); tab((i + d + tabs.length) % tabs.length, true); } }; }); ways.forEach((w, i) => w.hidden = i > 0);

// live TV, moved by the phone beside it
const shots = all('.screen img'), names = all('.shots button'); let shot = 0;
function show(k) { shot = Math.max(0, Math.min(shots.length - 1, k)); shots.forEach((e, i) => { e.classList.toggle('now', i === shot); e.ariaHidden = i !== shot; }); press(names, names[shot]); }
names.forEach((b, i) => b.onclick = () => show(i)); all('.hand button').forEach(b => b.onclick = () => show(+b.dataset.go ? shot + +b.dataset.go : 2)); show(0);

// the film goes to the next screen
const line = one('.line input'), places = all('.places > div'), stops = all('.line span');
line.oninput = () => { [places, stops].forEach(l => l.forEach((e, i) => e.classList.toggle('now', i === +line.value))); places.forEach((e, i) => e.ariaHidden = i !== +line.value); line.setAttribute('aria-valuetext', stops[line.value].textContent); };
line.oninput(); stops.forEach((s, i) => s.onclick = () => { line.value = i; line.oninput(); });

// the house, and the people in it
const rooms = all('.plan button'), tells = one('.tells'); rooms.forEach(b => b.onclick = () => { press(rooms, b); tells.textContent = b.dataset.say; again(tells); });
const faces = all('.faces button'), can = one('.can'), shelf = all('.shelf img');
faces.forEach(b => b.onclick = () => { press(faces, b); can.textContent = b.dataset.say; again(can); shelf.forEach(i => { const out = b.dataset.films !== '*' && !b.dataset.films.split(',').includes(i.dataset.room); if (!out && i.classList.contains('out')) again(i); i.classList.toggle('out', out); }); });

if (on) {
  all('.files-in li').forEach(e => e.style.setProperty('--i', [...e.parentElement.children].indexOf(e)));
  const look = new IntersectionObserver(l => l.forEach(x => { if (x.isIntersecting) { x.target.classList.add('in'); look.unobserve(x.target); } }), { rootMargin: '0px 0px -14% 0px' });
  all('.files-in').forEach(e => look.observe(e)); all('.why dl, .both, .places, .rooms, .faces, .shelf, .two, .get-it ul').forEach(e => { e.classList.add('see'); look.observe(e); });
}
