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
  }
}

document.querySelectorAll('.cmd button').forEach(b => b.onclick = async () => {
  const code = b.previousElementSibling;
  try { await navigator.clipboard.writeText(code.textContent); b.textContent = 'Copied'; }
  catch { getSelection().selectAllChildren(code); b.textContent = 'Selected'; }
  setTimeout(() => b.textContent = 'Copy', 2000);
});
