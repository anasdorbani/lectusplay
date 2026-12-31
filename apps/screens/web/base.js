'use strict';
// Small helpers. Everything here runs on Chromium 53: no async, no spread of objects, no Object.entries, no append().

function el(name, sort, words) {
  const e = document.createElement(name);
  if (sort) e.className = sort;
  if (words != null) e.textContent = words;
  return e;
}
/** Puts the second and all others into the first; what is null is left out. */
function put(into) {
  for (let i = 1; i < arguments.length; i++) if (arguments[i]) into.appendChild(arguments[i]);
  return into;
}
function empty(e) { while (e.firstChild) e.removeChild(e.firstChild); return e; }
function svg(box, size, shapes) {
  const e = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  e.setAttribute('viewBox', '0 0 ' + box); e.setAttribute('width', size[0]); e.setAttribute('height', size[1]);
  shapes.forEach(s => {
    const p = document.createElementNS('http://www.w3.org/2000/svg', 'path');
    for (const k in s) p.setAttribute(k, s[k]);
    e.appendChild(p);
  });
  return e;
}
function icon(name, size) {
  const i = ICONS[name];
  return svg(i[0] + ' ' + i[0], [size, size], i.slice(1).map(p => ({ d: p[0], fill: p[2] ? 'currentColor' : 'none', stroke: p[1] ? 'currentColor' : 'none', 'stroke-width': p[1], 'stroke-linecap': 'round', 'stroke-linejoin': 'round' })));
}
function mark(high) { return svg('120 96', [high * 1.25, high], MARK.map((d, i) => ({ d, fill: '#fff', 'fill-rule': i ? 'nonzero' : 'evenodd' }))); }
/** A picture that fades in once it is there, and goes away when there is none. */
function img(src) {
  const e = el('img');
  e.alt = '';
  e.onload = () => e.classList.add('on');
  e.onerror = () => { if (e.parentNode) e.parentNode.removeChild(e); };
  e.src = src;
  return e;
}
function two(n) { return (n < 10 ? '0' : '') + n; }
/** 38:12, or 2:29:00. */
function clock(s) {
  s = Math.max(0, Math.floor(s || 0));
  const h = Math.floor(s / 3600), m = Math.floor(s / 60) % 60;
  return (h ? h + ':' + two(m) : m) + ':' + two(s % 60);
}
/** 1 h 48 min. */
function long(s) {
  const m = Math.max(1, Math.round(s / 60)), h = Math.floor(m / 60);
  return h ? h + ' h' + (m % 60 ? ' ' + m % 60 + ' min' : '') : m + ' min';
}
const MONTHS = 'Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec'.split(' ');
/** 7 Nov 2026, of the day as Home writes it. */
function day(t) { const p = (t || '').slice(0, 10).split('-'); return p.length === 3 ? +p[2] + ' ' + MONTHS[p[1] - 1] + ' ' + p[0] : ''; }

/** What this TV keeps. In the installed app its frame keeps it (main.js), so nothing here is only on the disk. */
const Kept = {
  get(k) { try { return localStorage.getItem('lp.' + k) || ''; } catch (e) { return ''; } },
  set(k, v) { try { if (v) localStorage.setItem('lp.' + k, v); else localStorage.removeItem('lp.' + k); } catch (e) { /* then only until it is switched off */ } }
};
function random(bytes) {
  const b = new Uint8Array(bytes);
  crypto.getRandomValues(b);
  return hex(b);
}

// ---- SHA-256: the browser has it only for pages with a lock

function hex(b) { let s = ''; for (let i = 0; i < b.length; i++) s += (b[i] < 16 ? '0' : '') + b[i].toString(16); return s; }
function unhex(t) { const b = new Uint8Array(t.length >> 1); for (let i = 0; i < b.length; i++) b[i] = parseInt(t.substr(i * 2, 2), 16); return b; }
function utf8(t) { const s = unescape(encodeURIComponent(t)), b = new Uint8Array(s.length); for (let i = 0; i < b.length; i++) b[i] = s.charCodeAt(i); return b; }
const Sha = (() => {
  const K = new Int32Array(64), START = new Int32Array(8), w = new Int32Array(64);
  const part = x => ((x - Math.floor(x)) * 4294967296) | 0;
  for (let n = 2, c = 0; c < 64; n++) {
    let prime = true;
    for (let d = 2; d * d <= n; d++) if (n % d === 0) prime = false;
    if (!prime) continue;
    if (c < 8) START[c] = part(Math.sqrt(n));
    K[c++] = part(Math.cbrt(n));
  }
  /** One block of 16 words, `m`, into the state `h`. */
  function block(h, m) {
    for (let i = 0; i < 16; i++) w[i] = m[i];
    for (let i = 16; i < 64; i++) {
      const x = w[i - 15], y = w[i - 2];
      w[i] = (w[i - 16] + ((x >>> 7 | x << 25) ^ (x >>> 18 | x << 14) ^ x >>> 3) + w[i - 7] + ((y >>> 17 | y << 15) ^ (y >>> 19 | y << 13) ^ y >>> 10)) | 0;
    }
    let a = h[0], b = h[1], c = h[2], d = h[3], e = h[4], f = h[5], g = h[6], j = h[7];
    for (let i = 0; i < 64; i++) {
      const t = (j + ((e >>> 6 | e << 26) ^ (e >>> 11 | e << 21) ^ (e >>> 25 | e << 7)) + (e & f ^ ~e & g) + K[i] + w[i]) | 0;
      const u = (((a >>> 2 | a << 30) ^ (a >>> 13 | a << 19) ^ (a >>> 22 | a << 10)) + (a & b ^ a & c ^ b & c)) | 0;
      j = g; g = f; f = e; e = (d + t) | 0; d = c; c = b; b = a; a = (t + u) | 0;
    }
    h[0] += a; h[1] += b; h[2] += c; h[3] += d; h[4] += e; h[5] += f; h[6] += g; h[7] += j;
  }
  /** Goes on from `from`, which has taken `had` bytes. */
  function run(from, had, bytes) {
    const h = new Int32Array(from), n = bytes.length, all = new Uint8Array((n + 72) >> 6 << 6), v = new DataView(all.buffer), m = new Int32Array(16);
    all.set(bytes); all[n] = 128;
    v.setUint32(all.length - 8, Math.floor((had + n) / 536870912)); v.setUint32(all.length - 4, (had + n) << 3);
    for (let at = 0; at < all.length; at += 64) { for (let i = 0; i < 16; i++) m[i] = v.getInt32(at + i * 4); block(h, m); }
    return h;
  }
  function bytes(h) { const b = new Uint8Array(32), v = new DataView(b.buffer); for (let i = 0; i < 8; i++) v.setInt32(i * 4, h[i]); return b; }
  function pads(key) {
    if (key.length > 64) key = bytes(run(START, 0, key));
    return [0x36, 0x5c].map(x => {
      const m = new Int32Array(16), h = new Int32Array(START);
      for (let i = 0; i < 64; i++) m[i >> 2] |= ((key[i] || 0) ^ x) << (24 - i % 4 * 8);
      block(h, m);
      return h;
    });
  }
  const hash = b => bytes(run(START, 0, b));
  const hmac = (key, b) => { const p = pads(key); return bytes(run(p[1], 64, bytes(run(p[0], 64, b)))); };
  /** PBKDF2 for one block, some rounds at a time, so that the page goes on. */
  function slow(secret, salt, rounds) {
    const p = pads(secret), first = new Uint8Array(salt.length + 4), m = new Int32Array(16), out = new Int32Array(8), h = new Int32Array(8);
    first.set(salt); first[salt.length + 3] = 1;
    let u = run(p[1], 64, bytes(run(p[0], 64, first))), done = 1;
    out.set(u);
    m[8] = 0x80000000 | 0; m[15] = 96 * 8;
    return new Promise(ok => {
      (function some() {
        for (const end = Math.min(rounds, done + 4000); done < end; done++) {
          for (let k = 0; k < 2; k++) { for (let i = 0; i < 8; i++) m[i] = u[i]; h.set(p[k]); block(h, m); u.set(h); }
          for (let i = 0; i < 8; i++) out[i] ^= u[i];
        }
        if (done < rounds) setTimeout(some, 0); else ok(bytes(out));
      })();
    });
  }
  return { hash, hmac, slow };
})();
