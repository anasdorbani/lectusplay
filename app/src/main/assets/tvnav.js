// Remote-control navigation for any web page. Runs in every frame at document start.
(() => {
  if (window.__couchNav) return;
  const TAG = '__couchNav', CLICKABLE =
    'a[href],button,input:not([type=hidden]),select,textarea,summary,iframe,video,' +
    '[role=button],[role=link],[role=slider],[role=tab],[role=menuitem],[role=option],[role=checkbox],[role=switch],' +
    '[onclick],[contenteditable=true],[tabindex]:not([tabindex="-1"])';
  const DIRS = { ArrowUp: 'up', ArrowDown: 'down', ArrowLeft: 'left', ArrowRight: 'right' };
  let cur = null, lastRect = null, ring = null, active = window.top === window;
  let controlsUntil = 0, ack = null;

  const tell = m => { try { window.__couchHost && window.__couchHost.postMessage(m); } catch (_) {} };

  const vw = () => innerWidth, vh = () => innerHeight;
  const rectOf = e => e.getBoundingClientRect();
  const isText = e => e && (e.isContentEditable || e.tagName === 'TEXTAREA' ||
    (e.tagName === 'INPUT' && !/^(button|submit|reset|checkbox|radio|range|file|color|image)$/i.test(e.type)));

  // Elements styled as clickable without semantic markup (div + click handler).
  const pointerCache = new WeakMap();
  function looksClickable(e) {
    let v = pointerCache.get(e);
    if (v === undefined) {
      v = getComputedStyle(e).cursor === 'pointer' &&
        !(e.parentElement && getComputedStyle(e.parentElement).cursor === 'pointer') &&
        !e.closest('a[href],button');
      pointerCache.set(e, v);
    }
    return v;
  }

  // Players and widgets often live in shadow roots, which querySelectorAll does not enter.
  function deepAll(sel, root = document, out = []) {
    for (const e of root.querySelectorAll('*')) {
      if (e.matches(sel)) out.push(e);
      if (e.shadowRoot) deepAll(sel, e.shadowRoot, out);
    }
    return out;
  }
  // Videos and frames on the page, looked up once per key press rather than for every question about them.
  let found = null, foundAt = 0;
  function onPage(tag) {
    const now = performance.now();
    if (!found || now - foundAt > 60) { found = deepAll('video,iframe'); foundAt = now; }
    return found.filter(e => e.tagName === tag && e.isConnected);
  }
  function deepHit(x, y) {
    let h = document.elementFromPoint(x, y);
    while (h && h.shadowRoot) {
      const i = h.shadowRoot.elementFromPoint(x, y);
      if (!i || i === h) break;
      h = i;
    }
    return h;
  }

  // The largest box around a video that is still about its size: the player.
  function playerBox(v) {
    const r = rectOf(v), full = fullElement();
    if (full && full !== v && full.contains(v)) return full;                // the page behind it does not count
    let box = v;
    for (let p = v.parentElement; p && p !== document.body && p !== document.documentElement; p = p.parentElement) {
      const q = rectOf(p);
      if (q.width > r.width * 1.1 || q.height > r.height * 1.25) break;
      if (q.width >= r.width * 0.9 && q.height >= r.height * 0.9) box = p;
    }
    return box;
  }
  // The player inside a highlighted wrapper, unless the wrapper is a link or button with a preview clip.
  function videoIn(el) {
    if (el.tagName === 'VIDEO') return el;
    if (el.closest('a[href],button,[role=button],[role=link]')) return null;
    const r = rectOf(el);
    return [...(el.shadowRoot ? deepAll('video', el.shadowRoot) : []), ...deepAll('video', el)].find(v => {
      const q = rectOf(v); return q.width * q.height > 0.5 * r.width * r.height;
    }) || null;
  }

  function fullElement() {
    let full = document.fullscreenElement;
    while (full && full.shadowRoot && full.shadowRoot.fullscreenElement) full = full.shadowRoot.fullscreenElement;
    return full;
  }
  function modalRoot() {
    const full = fullElement();
    if (full) return full;
    const ds = [...document.querySelectorAll('dialog[open],[aria-modal=true]')].filter(d => {
      const r = rectOf(d); return r.width > 40 && r.height > 40 && getComputedStyle(d).visibility !== 'hidden';
    });
    return ds.length ? ds[ds.length - 1] : null;
  }

  function scrollsInside(e) {
    for (let p = e.parentElement; p && p !== document.body; p = p.parentElement) {
      if (p.scrollWidth > p.clientWidth + 4 || p.scrollHeight > p.clientHeight + 4) {
        const s = getComputedStyle(p);
        if (/(auto|scroll|hidden)/.test(s.overflowX + s.overflowY)) return true;
      }
    }
    return false;
  }

  // Something the viewer could scroll by hand, unlike a box that merely cuts off what sticks out.
  function scroller(e) {
    for (let p = e.parentElement; p && p !== document.body; p = p.parentElement) {
      if (p.scrollWidth <= p.clientWidth + 4 && p.scrollHeight <= p.clientHeight + 4) continue;
      const s = getComputedStyle(p); if (/(auto|scroll)/.test(s.overflowX + s.overflowY)) return p;
    }
    return null;
  }
  // A video, or a frame holding one, takes up the whole view.
  function covering() {
    const big = e => { const r = e && rectOf(e); return r && r.width >= vw() * 0.95 && r.height >= vh() * 0.9 ? e : null; };
    const b = bigFrame(); return big(mainVideo()) || big(b && b.f);
  }
  // And it is meant to stay put: moving the page or its box would only show emptiness.
  function immersive() {
    if (document.fullscreenElement) return true;
    const c = covering(); if (!c) return false;
    if (window.parent !== window) return true;
    for (let p = c; p; p = p.parentElement || (p.getRootNode().host || null)) if (getComputedStyle(p).position === 'fixed') return true;
    return false;
  }
  // Bring an item of a player's own menu into view without moving anything around it.
  function scrollWithin(e) {
    const p = scroller(e); if (!p) return;
    const r = rectOf(e), b = rectOf(p);
    if (r.top < b.top) p.scrollTop -= b.top - r.top + 8; else if (r.bottom > b.bottom) p.scrollTop += r.bottom - b.bottom + 8;
    if (r.left < b.left) p.scrollLeft -= b.left - r.left + 8; else if (r.right > b.right) p.scrollLeft += r.right - b.right + 8;
  }
  let stage = null;                                                         // worked out once per key press
  function setStage() {
    const v = mainVideo(), box = v && playerBox(v);
    stage = { fixed: immersive(), box, r: box && rectOf(box) };
  }
  function cutOff(e, r) {
    const x = r.left + r.width / 2, y = r.top + r.height / 2, out = (l, t, R, b) => x < l || x > R || y < t || y > b;
    if (stage.fixed && out(0, 0, vw(), vh())) return !scroller(e);
    const b = stage.r; return !!b && stage.box !== e && stage.box.contains(e) && out(b.left, b.top, b.right, b.bottom) && !scroller(e);
  }

  function usable(e, r) {
    if (r.width < 8 || r.height < (r.width > 100 && isBar(e) ? 2 : 8)) return false;   // timelines are often thin
    if (e.disabled || e.closest('[inert],[aria-hidden=true]') || cutOff(e, r)) return false;
    if (e.checkVisibility && !e.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true })) return false;   // faded out with its parent
    if (r.bottom < -vh() || r.top > 2 * vh() || r.right < -vw() || r.left > 2 * vw()) return false;
    if (e.tagName === 'IFRAME' && (r.width < 60 || r.height < 40)) return false;
    const s = getComputedStyle(e);
    if (s.visibility === 'hidden' || s.pointerEvents === 'none' || +s.opacity < 0.05) return false;
    const x = (Math.max(r.left, 0) + Math.min(r.right, vw())) / 2;
    const y = (Math.max(r.top, 0) + Math.min(r.bottom, vh())) / 2;
    if (x > 0 && y > 0 && x < vw() && y < vh() && r.right > 0 && r.left < vw() && r.bottom > 0 && r.top < vh()) {
      const hit = deepHit(x, y);
      if (hit && hit !== e && !e.contains(hit) && !hit.contains(e)) {
        const host = hit.getRootNode().host;
        const own = e.tagName === 'VIDEO' && playerBox(e).contains(hit);     // its own buttons lie on top
        if (!own && !(host && (host === e || e.contains(host))) && !scrollsInside(e)) return false;
      }
    }
    return true;
  }

  function gather(root, out) {
    if (root.shadowRoot) gather(root.shadowRoot, out);
    for (const e of root.querySelectorAll('*')) {
      if (e.shadowRoot) gather(e.shadowRoot, out);
      if (e === ring) continue;
      if (e.matches(CLICKABLE)) out.add(e);
      else if (e.offsetWidth && looksClickable(e)) out.add(e);
    }
  }

  function candidates() {
    const set = new Set();
    setStage();
    gather(modalRoot() || document, set);
    const list = [];
    for (const el of set) { const r = rectOf(el); if (usable(el, r)) list.push({ el, r }); }
    // Drop wrappers that merely surround another target of nearly the same size.
    return list.filter(a => !list.some(b => a !== b && a.el.contains(b.el) && a.el.tagName !== 'A' &&
      a.el.tagName !== 'BUTTON' && b.r.width * b.r.height > 0.8 * a.r.width * a.r.height));
  }

  function best(from, dir, list) {
    let win = null, score = Infinity;
    const horizontal = dir === 'left' || dir === 'right';
    for (const c of list) {
      if (c.el === cur || (cur && c.el.contains(cur) && c.el.tagName !== 'IFRAME')) continue;
      const r = c.r;
      let main;
      if (dir === 'right') main = r.left - from.right; else if (dir === 'left') main = from.left - r.right;
      else if (dir === 'down') main = r.top - from.bottom; else main = from.top - r.bottom;
      const slack = -0.5 * (horizontal ? Math.min(r.width, from.width) : Math.min(r.height, from.height));
      if (main < slack - 1) continue;
      const gap = horizontal
        ? Math.max(0, r.top - from.bottom + 1, from.top - r.bottom + 1)
        : Math.max(0, r.left - from.right + 1, from.left - r.right + 1);
      if (horizontal && gap > 0) continue;               // left/right stays in the row
      const offset = horizontal ? Math.abs(r.top + r.height / 2 - from.top - from.height / 2)
                                : Math.abs(r.left - from.left);
      const s = Math.max(0, main) + gap * 2 + offset * 0.15;
      if (s < score) { score = s; win = c.el; }
    }
    return win;
  }

  function drawRing() {
    if (!active || !cur || !cur.isConnected || playerMode()) { if (ring) ring.style.display = 'none'; return; }
    if (!ring) {
      ring = document.createElement('div');
      ring.setAttribute('aria-hidden', 'true');
      ring.style.cssText = 'all:initial;position:fixed;z-index:2147483647;pointer-events:none;box-sizing:border-box;' +
        'border:4px solid #fff;border-radius:10px;box-shadow:0 0 0 3px #17191E,inset 0 0 0 2px #17191E;' +
        'transition:left .12s,top .12s,width .12s,height .12s';
    }
    const host = modalRoot() || document.body || document.documentElement;
    if (ring.parentNode !== host) host.appendChild(ring);
    const r = rectOf(cur); lastRect = r;
    // Measure where "fixed 0,0" really is: a transformed ancestor shifts it.
    ring.style.display = 'block';
    const base = host === document.body ? { left: 0, top: 0 } : (() => {
      const l = ring.style.left, t = ring.style.top, tr = ring.style.transition;
      ring.style.transition = 'none'; ring.style.left = ring.style.top = '0px';
      const b = rectOf(ring); ring.style.left = l; ring.style.top = t; ring.offsetWidth; ring.style.transition = tr;
      return { left: b.left, top: b.top };
    })();
    ring.style.left = r.left - 5 - base.left + 'px'; ring.style.top = r.top - 5 - base.top + 'px';
    ring.style.width = r.width + 10 + 'px'; ring.style.height = r.height + 10 + 'px';
  }
  function follow(ms = 700) {
    const end = performance.now() + ms;
    const step = () => { drawRing(); if (performance.now() < end) requestAnimationFrame(step); };
    step();
  }

  function mouse(el, type) {
    const r = rectOf(el), C = type.startsWith('pointer') ? PointerEvent : MouseEvent;
    el.dispatchEvent(new C(type, { bubbles: !/(enter|leave)$/.test(type), cancelable: true, composed: true, view: window,
      clientX: r.left + r.width / 2, clientY: r.top + r.height / 2, pointerType: 'mouse', isPrimary: true }));
  }

  // Make a player show its buttons, as if a mouse moved over it. Some listen for one kind of event, some for the other.
  // Players in touch mode ignore mice and only react to someone tabbing through them.
  function wake(v, soft) {
    const r = rectOf(v), top = deepHit(r.left + r.width / 2, r.top + r.height / 2);
    for (const e of top && top !== v && playerBox(v).contains(top) ? [v, top] : [v]) { mouse(e, 'pointermove'); mouse(e, 'mousemove'); }
    if (!soft) v.dispatchEvent(new KeyboardEvent('keyup', { key: 'Tab', code: 'Tab', keyCode: 9, bubbles: true, composed: true }));
  }

  function select(el, dir) {
    if (cur && cur !== el && cur.isConnected) ['pointerout', 'mouseout', 'mouseleave'].forEach(t => mouse(cur, t));
    cur = el; active = true;
    const film = mainVideo();
    inPlayer = film && el !== film && !el.contains(film) && playerBox(film).contains(el) ? film : null;
    lastKey = Date.now();
    const fit = window.parent !== window ? 'nearest' : 'center';  // frames are often cut to size: scroll them as little as possible
    if (inPlayer || immersive()) scrollWithin(el); else el.scrollIntoView({ behavior: 'smooth', block: fit, inline: fit });
    if (el.tagName === 'IFRAME') { enterFrame(el, dir); return; }
    if (isText(el)) { if (document.activeElement && document.activeElement !== el) document.activeElement.blur(); window.focus(); }
    else el.focus({ preventScroll: true });
    ['pointerover', 'mouseover', 'mouseenter', 'mousemove'].forEach(t => mouse(el, t));
    follow();
  }

  function enterFrame(f, dir) {
    f.focus();
    follow(300);
    clearTimeout(ack);
    ack = setTimeout(() => { ack = null; window.focus(); f.blur(); }, 400); // frame has no script: keep control here
    f.contentWindow.postMessage({ [TAG]: 'enter', dir }, '*');
  }

  // ---- timelines and sliders ----
  const isSlider = e => e.matches('input[type=range],[role=slider]');
  const nameOf = e => [e.id, e.getAttribute('class'), e.getAttribute('aria-label'), e.title].join(' ');
  const isBar = e => isSlider(e) || (!e.closest('a[href]') && /progress|seek|scrub|timeline|slider|time-?rail|playbar/i.test(nameOf(e)));
  // The video whose timeline this is, or null for a volume slider, a carousel and so on.
  function timelineOf(e) {
    if (!e || !e.isConnected || !isBar(e) || /volume|sound|bright/i.test(nameOf(e))) return null;
    const v = mainVideo(); if (!v) return null;
    const box = playerBox(v), r = rectOf(e), b = rectOf(box);
    return r.width > 0.35 * b.width && r.height < Math.max(40, 0.15 * b.height) &&
      r.left > b.left - 20 && r.right < b.right + 20 && r.top >= b.top && (box.contains(e) || r.top < b.bottom + 30) ? v : null;
  }
  function nudge(e, dir) {
    const sign = dir === 'right' ? 1 : -1;
    if (e.tagName !== 'INPUT') {
      const key = sign > 0 ? 'ArrowRight' : 'ArrowLeft';
      for (const t of ['keydown', 'keyup']) e.dispatchEvent(new KeyboardEvent(t, { key, code: key, keyCode: sign > 0 ? 39 : 37, bubbles: true, cancelable: true, composed: true }));
      return;
    }
    const min = +(e.min || 0), max = +(e.max || 100), step = +e.step || (e.step === 'any' ? 0 : 1);
    const by = Math.max(step, step ? Math.round((max - min) / 20 / step) * step : (max - min) / 20);
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(e, Math.min(max, Math.max(min, +e.value + sign * by)));
    for (const t of ['input', 'change']) e.dispatchEvent(new Event(t, { bubbles: true, composed: true }));
  }

  // One press skips 10 seconds. Holding or pressing repeatedly speeds up. The video jumps once, when the
  // presses stop, so it does not have to load every point on the way.
  let seekV = null, target = 0, streak = 0, lastSign = 0, lastStep = 0, landing = null;
  function seek(v, sign) {
    const live = !isFinite(v.duration), s = v.seekable;
    if (live ? !s.length : !(v.duration > 0)) return;
    const start = live ? s.start(0) : 0, end = live ? s.end(s.length - 1) : v.duration;
    const now = Date.now(), gap = now - lastStep;
    if (gap < 100 && seekV === v && sign === lastSign) return;              // a held key repeats too fast to follow
    if (seekV !== v || !(landing || (v.seeking && gap < 5000))) target = v.currentTime;
    streak = seekV === v && sign === lastSign && gap < 700 ? streak + 1 : 0;
    seekV = v; lastSign = sign; lastStep = now;
    const step = streak < 8 ? 10 : streak < 20 ? 30 : 60;
    target = Math.max(start, Math.min(Math.max(start, end - 1), target + sign * step));
    tell('seek:' + Math.round(target - start) + ':' + Math.round(end - start));
    clearTimeout(landing);
    landing = setTimeout(() => { landing = null; v.currentTime = target; }, 350);
    wake(v, true);
  }

  // ---- video ----
  function mainVideo() {
    let v = null, a = 0;
    for (const e of onPage('VIDEO')) {
      const r = rectOf(e), s = r.width * r.height;
      if (s > a && (e.currentSrc || e.srcObject)) { v = e; a = s; }
    }
    return v;
  }
  let held = null;                                                          // paused with the remote while in player mode
  // The video fills this frame, so the arrows should act like a player's remote.
  function playerMode() {
    if (Date.now() < controlsUntil) return false;
    const v = mainVideo(); if (!v || v.readyState < 1) return false;
    const r = rectOf(v);
    const fills = r.width >= vw() * 0.95 && r.height >= vh() * 0.8 && r.top < vh() * 0.2 && r.top > -vh() * 0.2;
    return !!document.fullscreenElement || (fills && (held === v || (!v.paused && !v.muted)));
  }
  function bigFrame(root = document) {
    let f = null, a = 0;
    for (const e of root.tagName === 'IFRAME' ? [root] : root === document ? onPage('IFRAME') : deepAll('iframe', root)) {
      const r = rectOf(e), s = r.width * r.height;
      if (s > a) { f = e; a = s; }
    }
    return f && { f, a };
  }
  // The film is in an embedded player, not in a small or silent clip on this page.
  function framed(v) {
    const b = bigFrame(document.fullscreenElement || document); if (!b) return null;
    const r = v && rectOf(v);
    return !v || (b.a > r.width * r.height && (v.paused || v.muted)) ? b.f : null;
  }
  function media(cmd) {
    const v = mainVideo();
    if (v && !framed(v)) {
      if (cmd === 'controls') return showControls();
      if (cmd === 'toggle' || cmd === 'pause') held = (cmd === 'pause' || !v.paused) && playerMode() ? v : null;
      if (cmd === 'pause' || (cmd === 'toggle' && !v.paused)) wanted = 0;
      if (cmd === 'toggle') { tell(v.paused ? 'play' : 'pause'); v.paused ? v.play().catch(() => {}) : v.pause(); }
      if (cmd === 'pause') v.pause();
      if (cmd === 'fwd' || cmd === 'back') return seek(v, cmd === 'fwd' ? 1 : -1);
      wake(v);
      return;
    }
    for (const f of deepAll('iframe')) f.contentWindow && f.contentWindow.postMessage({ [TAG]: 'media', cmd }, '*');
  }

  // Full screen on the player's own box when there is one, so its buttons stay available.
  function fullScreen(v) {
    if (!document.fullscreenEnabled || document.fullscreenElement) return false;
    const box = playerBox(v);
    box.requestFullscreen().catch(() => v.requestFullscreen().catch(() => {}));
    return true;
  }
  // OK on a video: play, then full screen, then pause and resume.
  // Some players reset themselves while a film is still loading and then sit there stopped.
  // If that happens after the viewer asked to play, ask once more, unless they paused meanwhile.
  let wanted = 0;
  function keepWanted(v) {
    const until = wanted = Date.now() + 30000;
    v.addEventListener('emptied', () => setTimeout(() => {
      const now = mainVideo() || v;
      if (wanted === until && Date.now() < until && now.paused) startVideo(now);
    }, 500), { once: true });
  }
  function pressVideo(v) {
    if (!v.paused && v.muted) { wanted = Date.now(); v.muted = false; }      // sites often start silently
    if (!v.paused) return fullScreen(v) || media('toggle');
    keepWanted(v);
    startVideo(v);
  }
  function startVideo(v) {
    const r = rectOf(v), hit = deepHit(r.left + r.width / 2, r.top + r.height / 2);
    if (hit && hit !== v && !hit.contains(v)) {                            // the site's own play button
      let started = false;
      v.addEventListener('play', () => { started = true; }, { once: true });
      ['pointerdown', 'mousedown', 'pointerup', 'mouseup'].forEach(t => mouse(hit, t));
      if (typeof hit.click === 'function') hit.click(); else mouse(hit, 'click');
      setTimeout(() => { if (!started && v.paused && v.readyState > 0) v.play().catch(() => {}); }, 900);
      return;
    }
    if (v.currentSrc || v.srcObject) { tell('play'); v.play().catch(() => {}); } else v.click();
  }

  // Up or down in full screen: reveal the player's own buttons and highlight the first one.
  let resting = null;
  function rest() {
    if (Date.now() < controlsUntil) { resting = setTimeout(rest, controlsUntil - Date.now() + 100); return; }
    let a = document.activeElement;
    while (a && a.shadowRoot && a.shadowRoot.activeElement) a = a.shadowRoot.activeElement;
    const v = mainVideo();
    if (v && playerMode()) {                                                // tell the player it may hide its buttons again
      if (a && a !== document.body && a.tagName !== 'IFRAME') a.blur();
      if (!v.paused) v.dispatchEvent(new FocusEvent('blur', { relatedTarget: document.body, composed: true }));
    }
    drawRing();
  }
  function showControls() {
    const v = mainVideo();
    wake(v);
    controlsUntil = Date.now() + 6000;
    clearTimeout(resting);
    resting = setTimeout(rest, 6100);
    let tries = 0;
    const find = () => {
      const far = r => Math.hypot(r.left, vh() - r.bottom);
      const l = candidates().filter(c => c.el !== v && c.r.width * c.r.height < 0.2 * vw() * vh());
      if (l.length) select(l.reduce((a, b) => (far(b.r) < far(a.r) ? b : a)).el, 'down');
      else if (++tries < 8) { wake(v); controlsUntil = Date.now() + 6000; setTimeout(find, 350); }
    };
    setTimeout(find, 300);
    // Players hide their buttons after a moment; keep them while the highlight is on one.
    const keep = setInterval(() => { if (Date.now() > controlsUntil) clearInterval(keep); else wake(v); }, 1000);
  }

  // A player's buttons lie on top of its video, so plain directions cannot tell them apart.
  // Down from the video goes to its lowest rows; Up from the top row goes back to the video.
  let inPlayer = null, lastKey = 0;
  function withinPlayer(dir, list) {
    if (dir === 'down') {
      const v = videoIn(cur); if (!v) return null;
      const box = playerBox(v), b = rectOf(box);
      const low = list.filter(c => c.el !== cur && !c.el.contains(cur) && box.contains(c.el) && !c.el.contains(v) && c.r.top > b.top + b.height / 2);
      if (low.length) return low.reduce((a, c) => (c.r.top < a.r.top - 4 || (Math.abs(c.r.top - a.r.top) <= 4 && c.r.left < a.r.left) ? c : a)).el;
      wake(v);
    }
    if (dir === 'up' && inPlayer && inPlayer.isConnected) {
      const box = playerBox(inPlayer), inner = list.filter(c => box.contains(c.el) && !c.el.contains(inPlayer) && c.el !== inPlayer);
      const next = best(rectOf(cur), 'up', inner); if (next) return next;
      const film = list.find(c => c.el === inPlayer || (c.el.contains(inPlayer) && videoIn(c.el) === inPlayer));
      return film ? film.el : null;
    }
    return null;
  }

  // ---- keys ----
  function go(dir, again) {
    const list = candidates();
    // A playing video hides its buttons: bring them back, then look for them.
    const film = dir === 'down' && !again && cur && cur.isConnected && videoIn(cur);
    if (film && !film.paused && !withinPlayer(dir, list)) { const was = cur; setTimeout(() => { if (cur === was) go(dir, true); }, 250); return; }
    if (!cur || !cur.isConnected || !list.some(c => c.el === cur)) {
      const near = lastRect || { left: 0, top: 0, right: 0, bottom: 0 };
      const seen = list.filter(c => c.r.top >= 0 && c.r.top < vh() && c.r.left >= 0 && c.r.left < vw());
      seen.sort((a, b) => Math.hypot(a.r.left - near.left, a.r.top - near.top) - Math.hypot(b.r.left - near.left, b.r.top - near.top));
      if (seen.length) return select(seen[0].el, dir);
    }
    const from = cur && cur.isConnected ? rectOf(cur)
      : { left: 0, right: vw(), top: vh() / 2, bottom: vh() / 2, width: vw(), height: 0 };
    const next = (cur && cur.isConnected && withinPlayer(dir, list)) || best(from, dir, list);
    const vertical = dir === 'up' || dir === 'down', sign = dir === 'down' ? 1 : -1;
    if (next) {
      const r = rectOf(next);
      // Far away: scroll first, so nothing in between is skipped unseen.
      if (vertical && (r.top > vh() * 1.6 || r.bottom < -vh() * 0.6) && scrollPage(sign)) return;
      return select(next, dir);
    }
    if (vertical && window.parent === window && scrollPage(sign)) return;
    if (window.parent !== window) {
      active = false; drawRing();
      window.parent.postMessage({ [TAG]: 'exit', dir }, '*');
    }
  }
  function scrollPage(sign) {
    const s = document.scrollingElement; if (!s || covering()) return false;
    const before = s.scrollTop, max = s.scrollHeight - vh();
    if (sign > 0 ? before >= max - 2 : before <= 2) return false;
    scrollBy({ top: sign * vh() * 0.6, behavior: 'smooth' }); follow();
    return true;
  }
  function press() {
    if (!cur || !cur.isConnected) return go('down');
    if (cur.tagName === 'IFRAME') return enterFrame(cur, 'down');
    const vid = videoIn(cur);
    if (vid) return pressVideo(vid);
    if (isText(cur)) { cur.focus(); cur.click(); tell('text'); return; }
    ['pointerdown', 'mousedown', 'pointerup', 'mouseup'].forEach(t => mouse(cur, t));
    if (typeof cur.click === 'function') cur.click(); else mouse(cur, 'click');
    follow(1200);
  }

  addEventListener('keydown', e => {
    if (!e.isTrusted) return;
    const dir = DIRS[e.key], ok = e.key === 'Enter';
    if (!dir && !ok) return;
    const typing = isText(document.activeElement);
    if (typing && (ok || dir === 'left' || dir === 'right')) return;      // caret and submit stay native
    if (document.activeElement && document.activeElement.tagName === 'SELECT' && ok) return;
    e.preventDefault(); e.stopImmediatePropagation();
    if (typing) document.activeElement.blur();
    active = true; lastKey = Date.now();
    // The site put an embedded player in full screen: hand the keys to it.
    const inner = document.fullscreenElement && framed(mainVideo());
    if (inner) {
      inner.focus();
      if (ok && e.repeat) return;
      return inner.contentWindow.postMessage({ [TAG]: 'media', cmd: ok ? 'toggle' : { left: 'back', right: 'fwd' }[dir] || 'controls' }, '*');
    }
    if (playerMode()) {
      if (dir === 'left') return media('back');
      if (dir === 'right') return media('fwd');
      if (ok && e.repeat) return;
      if (ok) { const v = mainVideo(); return void (!v.paused && fullScreen(v) || media('toggle')); }
      return showControls();
    }
    if (controlsUntil) controlsUntil = Date.now() + 6000;
    if (cur && cur.isConnected && (dir === 'left' || dir === 'right')) {
      let v = timelineOf(cur);
      if (!v) { v = videoIn(cur); if (v && (v.paused || (v.muted && !wanted))) v = null; }   // on a playing video the arrows skip
      if (v) return seek(v, dir === 'right' ? 1 : -1);
      if (isSlider(cur)) return nudge(cur, dir);
    }
    if (ok && timelineOf(cur)) { if (!e.repeat) media('toggle'); return; }
    if (ok) { if (!e.repeat) press(); } else go(dir);
  }, true);
  addEventListener('keyup', e => {
    if (e.isTrusted && (DIRS[e.key] || e.key === 'Enter') && !isText(document.activeElement)) {
      e.preventDefault(); e.stopImmediatePropagation();
    }
  }, true);

  addEventListener('message', e => {
    const m = e.data; if (!m || typeof m !== 'object' || !m[TAG]) return;
    e.stopImmediatePropagation();
    if (m[TAG] === 'media' && e.source === window.parent) return media(String(m.cmd));
    if (m[TAG] === 'enter' && e.source === window.parent) {
      active = true; window.parent.postMessage({ [TAG]: 'entered' }, '*');
      if (!playerMode() && !(cur && cur.isConnected)) go('down'); else follow();
      return;
    }
    const f = deepAll('iframe').find(x => x.contentWindow === e.source);
    if (!f) return;
    if (m[TAG] === 'entered') { clearTimeout(ack); ack = null; active = false; drawRing(); }
    if (m[TAG] === 'exit' && Object.values(DIRS).includes(m.dir)) {
      if (immersive() && !best(rectOf(f), m.dir, candidates())) {            // nowhere to go: the player keeps the keys
        f.focus(); f.contentWindow.postMessage({ [TAG]: 'enter', dir: m.dir }, '*'); return;
      }
      cur = f; active = true; window.focus(); f.blur(); go(m.dir); follow(200);
    }
  }, true);

  addEventListener('scroll', () => drawRing(), { capture: true, passive: true });
  addEventListener('resize', () => drawRing());
  setInterval(() => {
    if (!cur) return;
    drawRing();
    // Players hide their buttons after a moment; keep them while the highlight is on one.
    if (active && inPlayer && inPlayer.isConnected && Date.now() - lastKey < 8000 && !playerMode()) wake(inPlayer);
  }, 500);
  Object.defineProperty(window, '__couchNav', { value: { media } });
})();
