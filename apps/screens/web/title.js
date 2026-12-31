'use strict';
// The page of a movie, a show or an episode.

class TitlePage extends Page {
  constructor(i) {
    super({});
    this.i = i; this.id = i.Id;
    this.all = this.add(new Pane({ left: 130, top: 0, wide: 1790, high: 1080, anchor: 90 }));
    this.season = null;
    this.head(i); this.load();
  }
  end() { this.over = true; }
  load() {
    const id = this.id, show = this.i.Type === 'Series', none = () => [];
    Home.media('/Items/' + id, { fields: 'LectusMarks' }).then(i => {
      if (this.over) return;
      this.i = i;
      const seasons = show ? Home.list('/Shows/' + id + '/Seasons').catch(none) : [], next = show ? nextOf(id).catch(() => null) : null;
      return Promise.all([seasons, next, i.LocalTrailerCount ? Home.media('/Items/' + id + '/LocalTrailers').catch(none) : [], i.SpecialFeatureCount ? Home.media('/Items/' + id + '/SpecialFeatures').catch(none) : [], this.like || Home.list('/Items/' + id + '/Similar', { limit: 16 }).catch(none)]);
    }).then(r => {
      if (this.over || !r) return;
      this.seasons = r[0]; this.next = r[1]; this.trailer = r[2][0]; this.extras = r[2].concat(r[3]); this.like = r[4];
      if (this.seasons.length) {
        const s = this.season || (this.next && this.next.SeasonId);
        return this.choose(this.seasons.filter(x => x.Id === s)[0] || this.seasons[0], true).then(() => this.draw());
      }
      this.draw();
    }).catch(e => { if (e.code === 404) this.say('This is no longer here.'); });
  }
  head(i) {
    const h = put(el('div'), tell(i));
    h.style.cssText = 'margin-left:26px;width:1240px;max-height:520px';
    const l = h.querySelector('.about'); if (l) { l.classList.remove('two'); l.style.cssText += ';max-height:168px;overflow:hidden'; }
    const at = Title.reached(i), flow = [];
    if (i.Type === 'Series') {
      const n = this.next;
      if (n) flow.push(button('play', (Title.reached(n) ? 'Continue ' : 'Play ') + Title.number(n), () => App.open(new Player(n)), true));
    } else {
      flow.push(button('play', at ? 'Continue, ' + long(Math.max(60, Title.long(i) - at)) + ' left' : 'Play', () => App.open(new Player(this.i)), true));
      if (at) flow.push(round('restart', 'From the start', () => App.open(new Player(this.i, 0))));
    }
    if (this.trailer) flow.push(round('trailer', 'Trailer', () => App.open(new Player(this.trailer, 0))));
    const u = i.UserData || {};
    flow.push(round(u.IsFavorite ? 'heart_full' : 'heart', u.IsFavorite ? 'In my list' : 'My list', () => this.change('/UserFavoriteItems/', 'IsFavorite')));
    flow.push(round('check', u.Played ? 'Seen' : 'Not seen', () => this.change('/UserPlayedItems/', 'Played')));
    if (u.IsFavorite) flow[flow.length - 2].e.classList.add('picked');
    if (u.Played) flow[flow.length - 1].e.classList.add('picked');
    if (i.Type === 'Episode' && i.SeriesId) flow.push(round('episodes', 'All episodes', () => Home.media('/Items/' + i.SeriesId).then(s => { const p = new TitlePage(s); p.season = i.SeasonId; App.open(p); })));
    const r = new Row({ high: 700, head: h, flow }), had = this.all.rows[0];
    r.at = had ? Math.min(had.at, flow.length - 1) : 0;
    this.top = r;
    this.all.set([r].concat(this.all.rows.slice(1)));
    if (!r.e) r.build();
    r.e.style.cssText += ';display:flex;flex-direction:column;justify-content:flex-end;padding-bottom:62px';
    r.strip.style.marginTop = '36px';
    this.light(); this.mark();
  }
  light() { Light.of(this.i); }
  change(path, what) {
    const u = this.i.UserData, on = !u[what];
    u[what] = on;
    this.head(this.i);
    Home.media(path + this.id, {}, on ? 'POST' : 'DELETE').then(() => this.load(), () => { u[what] = !on; this.head(this.i); });
  }
  /** Another season: its episodes, at the one that comes next. */
  choose(s, quiet) {
    if (this.season === s.Id && this.episodes && !quiet) return Promise.resolve();
    this.season = s.Id;
    return Home.list('/Shows/' + this.id + '/Episodes', { seasonId: s.Id, fields: 'Overview' }).then(l => { if (this.season === s.Id) { this.episodes = l; if (!quiet) this.draw(); } });
  }
  draw() {
    const rows = [], i = this.i, had = {};
    this.all.rows.forEach(r => { if (r.name) had[r.name] = r.at; });
    const was = this.all.row && this.all.row.name, add = (name, r) => { r.name = name; if (had[name] != null) r.at = Math.min(had[name], Math.max(0, r.count - 1)); rows.push(r); return r; };
    if (this.seasons && this.seasons.length) {
      add('seasons', new Row({ high: 76, flow: this.seasons.map(s => ({ e: el('div', 'word' + (s.Id === this.season ? ' picked' : ''), s.Name), ok: () => this.choose(s), light: () => { clearTimeout(this.soon); this.soon = setTimeout(() => this.choose(s), 350); } })) }));
      if (had.seasons == null) rows[0].at = Math.max(0, this.seasons.findIndex(s => s.Id === this.season));
      const l = this.episodes || [], first = l.findIndex(e => this.next && e.Id === this.next.Id), r = new Row({ high: 330, step: 398, fit: 4, count: l.length, at: Math.max(0, first), card: n => this.episode(l[n]) });
      r.from = Math.max(0, r.at - 1); r.name = 'episodes ' + this.season;
      if (had[r.name] != null) { r.at = Math.min(had[r.name], l.length - 1); }
      rows.push(r);
    }
    const cast = (i.People || []).slice(0, 24);
    if (cast.length) add('cast', new Row({ title: 'Cast', high: 320, step: 217, fit: 8, count: cast.length, card: n => {
      const p = cast[n];
      return { e: card({ face: true, wide: 169, high: 136, src: p.PrimaryImageTag ? Home.picture(p.Id, 'Primary', p.PrimaryImageTag, 200) : '', name: p.Name, below: true, under: p.Role || p.Type }), ok: () => App.open(new Grid({ title: p.Name, more: { personIds: p.Id, includeItemTypes: 'Movie,Video,Series', recursive: true } })) };
    } }));
    if (this.extras.length) add('extras', new Row({ title: 'Trailer and extras', high: 390, step: 398, fit: 4, count: this.extras.length, card: n => {
      const x = this.extras[n];
      return { e: card({ wide: 372, high: 209, src: Title.still(x, 400), name: x.Name, below: true, under: Title.long(x) ? long(Title.long(x)) : '' }), ok: () => App.open(new Player(x, 0)) };
    } }));
    if (this.like.length) add('like', new Row({ title: 'More like this', high: 400, step: 216, fit: 8, count: this.like.length, card: n => poster(this.like[n], 200) }));
    this.head(i);
    this.all.set([this.top].concat(rows));
    const n = was ? this.all.rows.findIndex(r => r.name === was) : 0;
    this.all.at = Math.max(0, n);
    this.mark();
  }
  episode(e) {
    const s = Title.long(e), at = Title.reached(e);
    return { e: card({ wide: 372, high: 209, src: Title.still(e, 400), name: (e.IndexNumber != null ? e.IndexNumber + '. ' : '') + e.Name, below: true, under: [day(e.PremiereDate), s ? long(s) : ''].filter(x => x).join(', '), part: at && s ? at / s : 0, seen: Title.seen(e) }), ok: () => App.open(new Player(e)) };
  }
  again() { this.load(); }
  back() { if (this.all.at) { this.all.at = 0; this.mark(); } else super.back(); }
}
