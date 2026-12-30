// One button for the device that looks at this page. Without this file the pages are a plain list.
const ua = navigator.userAgent, touch = navigator.maxTouchPoints > 1;
const mine = /AFT|Android TV|GoogleTV|BRAVIA|SMART-TV/.test(ua) ? 'tv' : /iPhone|iPad|iPod/.test(ua) || /Macintosh/.test(ua) && touch ? 'iphone' : /Android|CrOS/.test(ua) ? 'android'
  : /Windows/.test(ua) ? 'windows' : /Macintosh/.test(ua) ? 'mac' : /Linux|X11/.test(ua) ? 'linux' : '';
const own = document.getElementById('own'), row = document.querySelector(`[data-for="${mine}"]`);
if (own && mine) {
  const name = { tv: 'your TV', iphone: 'iPhone and iPad', android: 'Android', windows: 'Windows', mac: 'Mac', linux: 'Linux' }[mine];
  own.lastElementChild.textContent = (mine === 'iphone' ? 'See about ' : 'Download for ') + name;
  const os = document.querySelector('#os .' + mine);
  if (os) own.firstElementChild.replaceWith(os.firstElementChild.cloneNode(true));
  if (row) {
    own.href = mine === 'iphone' ? '#iphone' : row.href;
    const then = document.getElementById('then');
    then.href = '#' + mine; then.hidden = mine === 'iphone';
    row.parentElement.classList.add('mine');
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

// The list of contents: closed on a phone, and it marks where you are.
const toc = document.querySelector('.toc');
if (toc) {
  const small = matchMedia('(max-width: 900px)'), fit = () => toc.open = !small.matches; fit(); small.onchange = fit;
  const links = [...toc.querySelectorAll('a')], heads = links.map(l => document.getElementById(decodeURIComponent(l.hash.slice(1))));
  toc.onclick = e => { if (small.matches && e.target.closest('a')) toc.open = false; };
  const mark = () => { const n = heads.findLastIndex(h => h.getBoundingClientRect().top < innerHeight * .4); links.forEach((l, i) => { const on = i === Math.max(0, n); if (on !== l.classList.contains('here')) { l.classList.toggle('here', on); if (on && !small.matches) { l.setAttribute('aria-current', 'location'); const b = l.parentElement; b.scrollTop = l.offsetTop - b.offsetTop - b.clientHeight / 2; } else l.removeAttribute('aria-current'); } }); };
  const look = new IntersectionObserver(mark, { rootMargin: '0px 0px -60% 0px', threshold: [0, 1] }); heads.forEach(h => look.observe(h)); mark();
}
