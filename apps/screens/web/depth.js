'use strict';
// Titles in depth: whose marks they are, what was won, a page for an episode and one for a person. Never the show's marks, story or people at an episode (DESIGN.md, "Only its own words").

const MARKERS = ['Rotten Tomatoes', 'IMDb', 'Metacritic', 'TMDB', 'TVmaze', 'Trakt'];
const LOGOS = { 'IMDb': 'imdb', 'Metacritic': 'metacritic', 'TMDB': 'tmdb', 'Trakt': 'trakt', 'TVmaze': 'tvmaze' };

/** As in the other apps: the best known first. */
function inOrder(l) { const at = m => { const n = MARKERS.indexOf(m.From); return n < 0 ? 99 : n; }; return l.map((m, n) => [m, at(m) * 100 + n]).sort((a, b) => a[1] - b[1]).map(x => x[0]); }
/** A mark as its place gives it, with the logo of the place or its name. */
function markSign(m) {
  const whole = m.Of ? m.Mark * 100 / m.Of : 0, n = m.From === 'Metacritic' ? '' + Math.round(whole) : m.Of === 100 || m.From === 'TMDB' || m.From === 'Trakt' ? Math.round(whole) + '%' : (whole / 10).toFixed(1), e = el('span', 'mark-of');
  const logo = m.From === 'Rotten Tomatoes' ? (m.Mark < 60 ? 'rotten' : 'fresh') : LOGOS[m.From];
  if (logo) { const i = put(e, el('img')).lastChild; i.src = logo + '.png'; i.alt = m.From; } else put(e, el('span', 'from', m.From));
  return put(e, el('span', '', n));
}

/** Its first sentence, and the rest, which may be ''. */
function sentence(story) {
  const find = /[.!?\u2026]["\u201d\u2019)]*\s+(?=\S)/g;
  for (let m; (m = find.exec(story));) {
    const to = m.index + m[0].length;
    if (!/(^|[\s(])(Mr|Mrs|Ms|Dr|St|Jr|Sr|vs|No|Lt|[A-Z])\.\s*$/.test(story.slice(0, to))) return [story.slice(0, to).trim(), story.slice(to).trim()];
  }
  return [story.trim(), ''];
}

/** What it won, golden, and then what it was named for, grey. */
function awards(l) {
  const all = l.filter(a => a.Won).concat(l.filter(a => !a.Won));
  return new Row({ title: 'Awards', high: 190, flow: all.map(a => ({ e: put(el('div', 'award' + (a.Won ? ' won' : '')), icon('trophy', 34), put(el('div'), el('div', 'semi', a.Name), el('div', 'under', [a.Won ? 'Won' : 'Nominated', a.Year || ''].filter(x => x).join(', ')))) })) });
}

/** The quiet line at the end: who knows the facts, and who made the pictures. OK shows all of it. */
function thanks(i) {
  const from = i.LectusFrom || [], made = i.LectusCredits || [];
  if (!from.length && !made.length) return null;
  const e = el('div', 'thanks cut', (from.length ? ['From ' + from.join(', ')] : []).concat(made).join('. '));
  return new Row({ high: 120, flow: [{ e, ok: () => App.open(new Told(Title.name(i), (from.length ? ['Facts: ' + from.join(', ')] : []).concat(made).join('\n'))) }] });
}

/** A text alone, for one that is too long for its page. */
class Told extends Page {
  constructor(name, words) {
    super({ menu: false });
    const h = el('h1', 'cut', name);
    h.style.cssText = 'position:absolute;left:300px;top:96px;width:1320px;font-size:56px;line-height:68px';
    const box = el('div', 'long');
    this.text = put(box, el('p', '', words)).lastChild; this.box = box; this.down = 0;
    put(this.e, h, box);
  }
  key(k) {
    if (k === 'back' || k === 'ok') return this.back();
    if (k !== 'up' && k !== 'down') return;
    this.down = Math.max(0, Math.min(this.text.offsetHeight - this.box.offsetHeight, this.down + (k === 'down' ? 230 : -230)));
    this.text.style.transform = 'translateY(' + -this.down + 'px)';
  }
}

/** One episode. One that was not seen yet keeps its end to itself: a sentence of the story, and nobody's part. */
class EpisodePage extends Page {
  constructor(i) {
    super({});
    this.i = i; this.all = this.add(new Pane({ left: 130, top: 0, wide: 1790, high: 1080, anchor: 90 }));
    this.draw(); this.load();
  }
  end() { this.over = true; }
  load() {
    const n = this.asked = (this.asked || 0) + 1, id = this.i.Id, ok = () => !this.over && n === this.asked;
    Home.media('/Items/' + id, { fields: 'LectusMarks,LectusAwards' }).then(i => {
      if (!ok()) return;
      this.i = i; this.draw();
      const none = () => null;
      return Promise.all([this.show && this.show.Id === i.SeriesId ? this.show : Home.media('/Items/' + i.SeriesId).catch(none), Home.list('/Shows/' + i.SeriesId + '/Episodes', {}).catch(() => [])]).then(r => {
        if (!ok()) return;
        const at = r[1].findIndex(e => e.Id === id);
        this.show = r[0]; this.before = r[1][at - 1]; this.after = at < 0 ? null : r[1][at + 1];
        this.draw();
      });
    }).catch(e => { if (ok() && e.code === 404) { this.say('This is no longer here.'); this.all.set([]); } });
  }
  /** Its own story: one that is word for word the show's counts as none. */
  story() {
    const own = (this.i.Overview || '').trim(), show = this.show && (this.show.Overview || '').trim();
    return own && own !== show ? own : '';
  }
  draw() {
    const i = this.i, u = i.UserData || {}, at = Title.reached(i), had = this.all.row && this.all.row.name, was = this.top && this.top.at, story = this.story(), two = sentence(story), shut = !u.Played && !this.read && !!two[1];
    const h = el('div', 'tell'), facts = Title.facts(i);
    h.style.cssText = 'margin-left:26px;width:1240px;max-height:560px';
    put(h, el('p', 'semi soft cut', i.SeriesName || ''), el('h1', 'two', i.Name));
    put(h, facts);
    if (story) {
      const p = put(h, el('p', 'about', shut ? two[0] : story)).lastChild;
      p.style.cssText = 'margin-top:14px;max-height:168px;overflow:hidden';
      if (shut) put(h, el('p', 'melts', two[1]));
      this.about = p;
    }
    facts.style.marginTop = '14px';
    const flow = [button('play', at ? 'Continue, ' + long(Math.max(60, Title.long(i) - at)) + ' left' : u.Played ? 'Play again' : 'Play', () => App.open(new Player(this.i)), true)];
    if (at) flow.push(round('restart', 'From the start', () => App.open(new Player(this.i, 0))));
    flow.push(round('check', u.Played ? 'Seen' : 'Not seen', () => this.seen()));
    if (u.Played) flow[flow.length - 1].e.classList.add('picked');
    if (shut) flow.push(button('eye', 'Read all of it', () => { this.read = true; this.draw(); this.open(); }));
    else if (story.length > 260) flow.push(round('more', 'All of the story', () => App.open(new Told(i.Name, story))));
    if (i.SeriesId) flow.push(round('episodes', 'All episodes', () => Home.media('/Items/' + i.SeriesId).then(s => { const p = new TitlePage(s); p.season = i.SeasonId; App.open(p); }, () => {})));
    if (this.before) flow.push(button('left', Title.number(this.before), () => this.beside(this.before)));
    if (this.after) flow.push(button('right', Title.number(this.after), () => this.beside(this.after)));
    const top = this.top = new Row({ high: 700, head: h, flow, at: was ? Math.min(was, flow.length - 1) : 0 }), rows = [top];
    top.name = 'top'; top.build();
    top.e.style.cssText += ';display:flex;flex-direction:column;justify-content:flex-end;padding-bottom:62px';
    top.strip.style.marginTop = '36px';
    const add = (name, r) => { if (r) { r.name = name; const o = this.all.rows.filter(x => x.name === name)[0]; if (o) r.at = Math.min(o.at, r.count - 1); rows.push(r); } };
    if ((i.People || []).length) add('cast', people('Cast and guests', i.People, !u.Played));
    if ((i.LectusAwards || []).length) add('awards', awards(i.LectusAwards));
    add('thanks', thanks(i));
    this.all.set(rows);
    this.all.at = Math.max(0, rows.findIndex(r => r.name === had));
    // Its own picture; the show's wide one says nothing about it, and the name of the show stands there anyway.
    Light.set(Title.own(i, 1280));
    this.mark();
  }
  /** What does not fit is read on a page of its own. */
  open() { if (this.about && this.about.scrollHeight > this.about.clientHeight + 4) App.open(new Told(this.i.Name, this.story())); }
  seen() {
    const u = this.i.UserData = this.i.UserData || {}, on = !u.Played;
    u.Played = on; this.draw();
    Home.media('/UserPlayedItems/' + this.i.Id, {}, on ? 'POST' : 'DELETE').then(() => this.load(), () => { u.Played = !on; this.draw(); });
  }
  /** In the place of this one: Back goes to where the first was opened. */
  beside(e) { this.i = e; this.before = this.after = null; this.read = false; this.top.at = 0; this.all.at = 0; this.draw(); this.load(); }
  again() { this.load(); }
  back() { if (this.all.at) { this.all.at = 0; this.mark(); } else super.back(); }
}

/** Faces with their parts; `quiet` leaves out what guests play. */
function people(title, l, quiet) {
  // Who directs and plays stands there once, with both.
  const own = p => p.Type === 'GuestStar' && quiet ? 'Guest' : p.Role || (p.Type === 'GuestStar' ? 'Guest' : p.Type), all = [], parts = {};
  l.forEach(p => { if (!parts[p.Id]) { parts[p.Id] = []; all.push(p); } if (parts[p.Id].indexOf(own(p)) < 0) parts[p.Id].push(own(p)); });
  l = all.slice(0, 24);
  return new Row({ title, high: 320, step: 217, fit: 8, count: l.length, card: n => {
    const p = l[n], under = parts[p.Id].map((x, k) => k && JOBS[x] ? x.toLowerCase() : x).join(', ');
    return { e: card({ face: true, wide: 169, high: 136, src: p.PrimaryImageTag ? Home.picture(p.Id, 'Primary', p.PrimaryImageTag, 200) : '', name: p.Name, below: true, under }), ok: () => App.open(new Person(p)) };
  } });
}

const JOBS = { Actor: 'Actor', GuestStar: 'Actor', Director: 'Director', Writer: 'Writer', Creator: 'Creator', Composer: 'Composer', Producer: 'Producer', Author: 'Author' };

/** Somebody: who they are, and what of theirs is here. */
class Person extends Page {
  constructor(p) {
    super({});
    this.p = p; this.all = this.add(new Pane({ left: 130, top: 0, wide: 1790, high: 1080, anchor: 40 }));
    this.head = el('div', 'who-is'); this.jobs = [];
    this.top(p.PrimaryImageTag); this.wait(330, 200, 300, 216); this.load();
    Light.set('');
  }
  end() { this.over = true; clearTimeout(this.soon); }
  top(tag) {
    const p = this.p, f = card({ face: true, wide: 220, high: 220, src: tag ? Home.picture(p.Id, 'Primary', tag, 300) : '', name: p.Name }), t = el('div');
    f.style.position = 'relative'; f.style.flexShrink = 0;
    put(t, el('h1', 'cut', p.Name), this.jobs.length ? el('p', 'soft semi', this.jobs.join(', ')) : null);
    t.style.cssText = 'margin-left:48px;max-width:1300px';
    put(empty(this.head), f, t);
  }
  load() {
    const own = (type, more) => Home.list('/Items', Object.assign({ personIds: this.p.Id, includeItemTypes: type, recursive: true, sortBy: 'PremiereDate,ProductionYear', sortOrder: 'Descending', fields: 'People', limit: 60 }, more)).catch(() => []);
    Promise.all([Home.media('/Items/' + this.p.Id).catch(() => ({})), own('Movie,Video'), own('Series'), own('Episode')]).then(r => {
      if (this.over) return;
      this.there();
      // What they are in most of what is here comes first.
      const n = {}, mine = i => (i.People || []).filter(x => x.Id === this.p.Id);
      r[1].concat(r[2], r[3]).forEach(i => mine(i).forEach(x => { const j = JOBS[x.Type]; if (j) n[j] = (n[j] || 0) + 1; }));
      this.jobs = Object.keys(n).sort((a, b) => n[b] - n[a]).map((j, k) => k ? j.toLowerCase() : j);
      const tags = r[0].ImageTags || {};
      this.top(tags.Primary || this.p.PrimaryImageTag);
      const part = i => mine(i).map(x => x.Type === 'GuestStar' && !Title.seen(i) ? 'Guest' : x.Role || JOBS[x.Type] || '').filter(x => x)[0] || String(i.ProductionYear || ''), rows = [];
      [['Movies', r[1]], ['Shows', r[2]], ['Episodes', r[3]]].forEach(g => {
        const l = g[1], first = !rows.length;
        if (l.length) rows.push(new Row({ title: g[0], high: 448, step: 216, fit: 8, count: l.length, card: k => poster(l[k], 200, null, { below: true, under: part(l[k]) }) }));
        if (l.length && first) this.first = rows[0];
      });
      const t = thanks({ Name: this.p.Name, LectusFrom: r[0].LectusFrom, LectusCredits: r[0].LectusCredits });
      if (t) rows.push(t);
      const at = this.all.at, was = this.all.rows.map(x => x.at);
      if (!rows.length) { put(this.e, this.head); this.head.style.cssText = 'position:absolute;left:156px;top:70px'; this.say('Nothing of theirs is here.'); return; }
      // The face stands over the first row and goes up with it.
      const space = 320, o = rows[0];
      o.high += space; o.build(); o.e.insertBefore(this.head, o.e.firstChild);
      o.e.style.cssText += ';padding-top:0'; this.head.style.cssText = 'height:' + space + 'px;margin-left:26px;padding-top:50px';
      if (!o.o.flow) o.strip.style.top = space + 58 + 'px';
      this.all.set(rows);
      rows.forEach((x, k) => { if (was[k]) x.at = Math.min(was[k], x.count - 1); });
      this.all.at = Math.min(at, rows.length - 1);
      this.mark();
    });
  }
  again() { this.load(); }
  back() { if (this.all.at) { this.all.at = 0; this.mark(); } else super.back(); }
}
