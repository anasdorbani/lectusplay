// One button for the device that looks at this page. Without this file the pages are a plain list.
const ua = navigator.userAgent, touch = navigator.maxTouchPoints > 1;
const mine = /AFT|Android TV|GoogleTV|BRAVIA|SMART-TV/.test(ua) ? 'tv' : /iPhone|iPad|iPod/.test(ua) || /Macintosh/.test(ua) && touch ? 'iphone' : /Android|CrOS/.test(ua) ? 'android'
  : /Windows/.test(ua) ? 'windows' : /Macintosh/.test(ua) ? 'mac' : /Linux|X11/.test(ua) ? 'linux' : '';
const own = document.getElementById('own'), then = document.getElementById('then'), row = document.querySelector(`[data-for="${mine}"]`);
if (own && mine) {
  const name = { tv: 'your TV', iphone: 'iPhone and iPad', android: 'Android', windows: 'Windows', mac: 'Mac', linux: 'Linux' }[mine];
  own.lastElementChild.textContent = (mine === 'iphone' ? 'See about ' : 'Download for ') + name;
  const os = document.querySelector('#os .' + mine);
  if (os) own.firstElementChild.replaceWith(os.firstElementChild.cloneNode(true));
  if (row) row.parentElement.classList.add('mine');
  if (row && then) { // the page with the steps; on the front page the button leads to the list
    own.href = mine === 'iphone' ? '#iphone' : row.href;
    then.href = '#' + mine; then.hidden = mine === 'iphone';
    document.getElementById(mine).open = true;
  }
}

document.querySelectorAll('.cmd button').forEach(b => b.onclick = async () => {
  const code = b.previousElementSibling;
  try { await navigator.clipboard.writeText(code.textContent); b.textContent = 'Copied'; }
  catch { getSelection().selectAllChildren(code); b.textContent = 'Selected'; }
  setTimeout(() => b.textContent = 'Copy', 2000);
});

// A link to a step opens it, also one inside of it.
const open = () => { const e = location.hash && document.getElementById(decodeURIComponent(location.hash.slice(1))), d = e && e.closest('details'); if (d && !d.open) { d.open = true; d.scrollIntoView(); } };
addEventListener('hashchange', open); open();

// The guide was one long page. A link to a part of it goes on to the page that has it now.
const part = location.hash && document.getElementById(decodeURIComponent(location.hash.slice(1)));
const moved = document.querySelector('.moved');
if (moved) { moved.open = false; if (part && moved.contains(part)) location.replace(part.href); }
if (moved) addEventListener('hashchange', () => { const a = document.getElementById(decodeURIComponent(location.hash.slice(1))); if (a && moved.contains(a)) location.replace(a.href); });

// The menu of the guide: closed on a phone, and it shows where you are in it.
const menu = document.querySelector('.menu');
if (menu) {
  const small = matchMedia('(max-width: 900px)'), fit = () => menu.open = !small.matches; fit(); small.onchange = fit;
  const here = menu.querySelector('[aria-current]'), box = menu.querySelector('nav');
  if (here && !small.matches) box.scrollTop = here.offsetTop - box.offsetTop - box.clientHeight / 2;
}

// The search of the guide, over the names of its pages and their headings (guide/search.js).
const find = document.querySelector('.find');
if (find && typeof GUIDE !== 'undefined') {
  const box = find.querySelector('input'), list = find.querySelector('ul'), said = find.querySelector('[role=status]');
  const flat = s => s.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase();
  const all = GUIDE.flatMap(([page, name, about, heads]) => [{ to: page, name, under: about, in: flat(name), also: flat(about) }, ...heads.map(([id, h]) => ({ to: page + '#' + id, name: h, under: name, in: flat(h), also: flat(name) }))]);
  const row = (x) => { const l = document.createElement('li'), a = document.createElement(x.to ? 'a' : 'p'); a.textContent = x.name; if (x.to) { a.href = find.dataset.up + x.to; const s = document.createElement('span'); s.textContent = x.under; a.append(s); } l.append(a); return l; };
  // Every word has to be there. The name counts more than what stands under it, and its beginning most.
  const look = () => {
    const words = flat(box.value).split(/\s+/).filter(Boolean);
    const value = x => words.reduce((n, w) => { const i = (' ' + x.in).indexOf(' ' + w); return n < 0 ? n : i === 0 ? n + 4 : i > 0 ? n + 3 : x.in.includes(w) ? n + 2 : x.also.includes(w) ? n + 1 : -1; }, 0) + (x.to.includes('#') ? 0 : .5);
    const hits = words.length ? all.map(x => [value(x), x]).filter(h => h[0] >= 1).sort((a, b) => b[0] - a[0]).slice(0, 8).map(h => h[1]) : [];
    list.replaceChildren(...(words.length && !hits.length ? [{ name: 'Nothing found. Try one other word.' }] : hits).map(row));
    said.textContent = words.length ? hits.length + ' found' : '';
  };
  const step = by => { const l = [box, ...list.querySelectorAll('a')], n = l.indexOf(document.activeElement) + by; if (l[n]) l[n].focus(); };
  box.oninput = look;
  box.onfocus = () => { if (box.value && !list.firstChild) look(); };
  find.onsubmit = e => { e.preventDefault(); list.querySelector('a')?.click(); };
  find.onkeydown = e => {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); step(e.key === 'ArrowDown' ? 1 : -1); }
    if (e.key === 'Escape') { box.value = ''; look(); box.focus(); }
  };
  find.addEventListener('focusout', e => { if (!find.contains(e.relatedTarget)) list.replaceChildren(); });
  list.onpointerdown = e => { if (e.target.closest('a')) e.preventDefault(); }; // the list stays until the press has done its work
  list.onclick = e => { if (e.target.closest('a')) setTimeout(() => { list.replaceChildren(); box.value = ''; }); };
  find.hidden = false;
}

// The list of contents: closed on a phone, and it marks where you are.
const toc = document.querySelector('.toc');
if (toc) {
  const small = matchMedia(toc.closest('.book') ? '(max-width: 1199px)' : '(max-width: 900px)'), fit = () => toc.open = !small.matches; fit(); small.onchange = fit;
  const links = [...toc.querySelectorAll('a')], heads = links.map(l => document.getElementById(decodeURIComponent(l.hash.slice(1))));
  toc.onclick = e => { if (small.matches && e.target.closest('a')) toc.open = false; };
  const mark = () => { const n = heads.findLastIndex(h => h.getBoundingClientRect().top < innerHeight * .4); links.forEach((l, i) => { const on = i === Math.max(0, n); if (on !== l.classList.contains('here')) { l.classList.toggle('here', on); if (on && !small.matches) { l.setAttribute('aria-current', 'location'); const b = l.parentElement; b.scrollTop = l.offsetTop - b.offsetTop - b.clientHeight / 2; } else l.removeAttribute('aria-current'); } }); };
  const look = new IntersectionObserver(mark, { rootMargin: '0px 0px -60% 0px', threshold: [0, 1] }); heads.forEach(h => look.observe(h)); mark();
}
