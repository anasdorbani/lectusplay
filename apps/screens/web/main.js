'use strict';
// The app: its pages, the keys, and what it does at the start.

const App = {
  pages: [], panel: null, menu: Menu, lit: null, pointer: false, holding: 0, faces: null, joining: false,
  get page() { return App.pages[App.pages.length - 1]; },
  /** Inside the installed app of a TV: a frame of its own, which keeps what lets it in (apps/screens/shell). */
  framed: window.parent !== window,

  mark(e) {
    if (App.lit === e) return;
    if (App.lit) App.lit.classList.remove('on');
    App.lit = e;
    if (e) e.classList.add('on');
  },
  open(p) {
    Menu.close();
    if (p instanceof Player || p instanceof LivePlayer) Music.stop();
    if (App.page) App.page.e.classList.add('away');
    App.pages.push(p); put(App.e, p.e);
    App.dress(); p.mark();
  },
  root(p) {
    App.shut();
    App.pages.forEach(x => { x.end(); App.e.removeChild(x.e); });
    App.pages = [];
    App.open(p);
  },
  /** One page up; from the first page of a place to Home, and from Home out of the app. */
  back() {
    if (App.pages.length < 2) { if (App.page.place === 'home' || !App.page.menu) App.leave(); else App.root(new Shelf('home')); return; }
    const p = App.pages.pop();
    p.end(); App.e.removeChild(p.e);
    App.page.e.classList.remove('away', 'come');
    App.dress(); App.page.mark(); App.page.again();
  },
  dress() {
    const p = App.page;
    Menu.e.style.display = p.menu ? '' : 'none'; Light.e.style.display = p.menu ? '' : 'none';
    for (let n = App.pages.length - 1; n >= 0; n--) if (App.pages[n].place) { Menu.here(App.pages[n].place); break; }
  },
  show(panel) { App.shut(); App.panel = panel; put(App.e, panel.e); panel.mark(); },
  shut() {
    if (!App.panel) return;
    App.e.removeChild(App.panel.e); App.panel = null;
    if (App.page) App.page.mark();
  },
  key(k) { if (!(App.page instanceof Shots) && Music.key(k)) return; (App.panel || (Menu.on ? Menu : App.page)).key(k); },
  leave() { if (App.framed) App.tell({ leave: true }); },
  tell(m) { m.lectusplay = 1; window.parent.postMessage(m, '*'); },

  device() {
    let id = App.id || Kept.get('id');
    if (!id) Kept.set('id', id = random(8));
    App.id = id;
    return { id, name: App.name || Tv.name, kind: 'tv' };
  },
  joined(token) {
    Home.token = token;
    if (App.framed) App.tell({ joined: { token, home: Home.id } }); else Kept.set('token', token);
    App.enter();
  },
  /** This device was let go. */
  gone() {
    if (!Home.token) return;
    Music.stop(); Home.token = '';
    if (App.framed) App.tell({ gone: true }); else Kept.set('token', '');
    App.root(new Join());
  },
  enter() { App.root(new Page({ menu: false })); App.who(false); },
  /** Who is watching: asked when there are several people, or a PIN. */
  who(again) {
    Home.people().then(l => {
      App.people = l;
      const ready = w => { Music.stop(); Home.who = w.who; Kept.set('who', w.who); App.root(new Shelf('home')); App.listen(); App.live(); App.kinds(); Time.start(); };
      if (!l.length) return ready({ who: '0' });
      if (l.length === 1 && !l[0].pin) return ready(l[0]);
      const p = new Who(l, ready);
      if (again) App.open(p); else App.root(p);
    }).catch(e => {
      if (e.code === 401) return;
      if (!again) App.page.say('Home does not answer. Is it switched on?');
      setTimeout(() => { if (!again && Home.token) App.who(false); }, 4000);
    });
  },
  /** Whether there are channels for whoever watches. The first time Home may have to fetch them, which takes a while. */
  live() {
    const who = Home.who;
    Menu.has('live', false);
    Channels.ask('').then(r => { if (who === Home.who && Home.token) Menu.has('live', r.count > 0); }, () => {});
  },
  /** Whether there are music and photos. */
  kinds() {
    const who = Home.who;
    [['music', 'MusicAlbum'], ['photos', 'PhotoAlbum']].forEach(k => Home.media('/Items', { includeItemTypes: k[1], recursive: true, limit: 1 }).then(r => { if (who === Home.who && Home.token) Menu.has(k[0], r.TotalRecordCount > 0); }, () => {}));
  },
  /** Hears when films came or went. */
  listen() {
    const n = App.hears = (App.hears || 0) + 1;
    let library = 0, since = Home.rev || 0, asks = '', places = '', quiet = 0;
    (function on() {
      if (App.hears !== n || !Home.token) return;
      Home.ask('GET', '/v1/wait?since=' + since + '&library=' + library + '&known=' + asks + (App.framed ? '&at=' + places : ''), null, 90000).then(r => {
        quiet = 0;
        // Where else this Home can be reached, for the frame, which looks for it at the start.
        if (r.addresses) { places = r.at || ''; App.tell({ places: r.addresses.map(a => a.at) }); }
        const news = library && r.library !== library;
        if (r.rev !== since && since) { clearTimeout(App.soon); App.soon = setTimeout(() => { if (Home.token) Channels.ask('').then(x => Menu.has('live', x.count > 0), () => {}); }, 3000); }
        library = r.library || library; since = r.rev; asks = (r.asks || []).map(a => a.ask).join(',');
        if (news) App.kinds();
        if (news && App.page.menu && !App.panel) App.page.again();
        setTimeout(on, 1500);
      }, e => { if (App.framed && !e.code && ++quiet > 1) App.tell({ lost: true }); setTimeout(on, 10000); });
    })();
  }
};

(function start() {
  // Only a file, which is what an installed app is made of, may be around this page. A website that puts it in a frame gets nothing, not even the question to be let in.
  // The older TVs call a file "null"; other browsers call websites in a sandbox so.
  const around = location.ancestorOrigins;
  if (App.framed && !(around && around.length === 1 && (around[0] === 'file://' || around[0] === 'null' && Tv.tv))) return;
  App.e = document.getElementById('app');
  App.film = document.getElementById('film');
  put(App.e, Light.e, Menu.e);
  Menu.build(); Tv.keys();
  const fit = () => { const s = Math.min(window.innerWidth / 1920, window.innerHeight / 1080) || 1; [App.e, App.film].forEach(e => { e.style.transform = s === 1 ? '' : 'scale(' + s + ')'; }); };
  window.addEventListener('resize', fit); fit();

  const press = e => {
    const types = App.page instanceof Search && !App.panel && !Menu.on, letter = e.key && e.key.length === 1 && !e.ctrlKey && !e.metaKey ? e.key : '';
    let k = types && letter ? 'letter ' + letter : e.keyCode === 32 ? 'toggle' : Tv.key(e.keyCode);
    if (k === 'erase' && !types) k = 'back';
    if (!k) return;
    App.pointer = false;
    e.preventDefault();
    App.repeat = e.repeat;
    if (!App.page) return;
    // Where holding OK means something else, a short press counts when it is let go.
    if (k === 'ok') {
      if (App.holding) return;
      const t = !App.panel && !Menu.on && !e.repeat && App.page.held && App.page.held();
      if (t) { App.holding = setTimeout(() => { App.holding = -1; t.hold(); }, 600); return; }
    }
    App.key(k);
  };
  window.addEventListener('keydown', press);
  window.addEventListener('keyup', e => {
    if (Tv.key(e.keyCode) !== 'ok' || !App.holding) return;
    const short = App.holding !== -1;
    clearTimeout(App.holding); App.holding = 0;
    if (short) App.key('ok');
  });
  window.addEventListener('mousemove', e => { if (e.movementX || e.movementY) App.pointer = true; if (App.page && App.page.stir) App.page.stir(); });
  let last = 0;
  window.addEventListener('wheel', e => { if (Date.now() - last > 120 && e.deltaY && App.page) { last = Date.now(); App.key(e.deltaY > 0 ? 'down' : 'up'); } });

  const go = () => {
    if (!App.framed) { Home.token = Kept.get('token'); return Home.token ? App.enter() : App.root(new Join()); }
    // Only the frame around this page may hand over what lets it in.
    window.addEventListener('message', e => {
      const m = e.data;
      if (e.source !== window.parent || !m || m.lectusplay !== 1) return;
      if (m.prove) Home.ask('POST', '/v1/prove', m.prove).then(r => App.tell({ proof: r }), w => App.tell({ proof: null, code: w.code }));
      else if (m.enter) { App.id = m.enter.id; App.name = m.enter.name; Home.token = m.enter.token || ''; if (Home.token) App.enter(); else App.root(new Join()); }
      else if (m.key && App.page) App.key(m.key);
    });
    App.tell({ ready: true });
  };
  const x = new XMLHttpRequest();
  x.open('GET', 'faces.json');
  x.onload = () => { App.faces = JSON.parse(x.responseText); go(); };
  x.send();
})();
