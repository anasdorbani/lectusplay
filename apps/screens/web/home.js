'use strict';
// Every question this app asks LectusPlay Home. It is the page of that Home, so all of them go to where it came from (docs/home.md, docs/library.md).

const Home = {
  /** What the address has in front of "/tv/": mostly nothing. */
  base: location.pathname.replace(/\/tv\/[^/]*$/, ''),
  /** How it is written for others: "192.168.1.20:18333", or with https and a path. */
  at: location.protocol === 'https:' ? location.origin + location.pathname.replace(/\/tv\/[^/]*$/, '') : location.hostname + ':' + (location.port || 80),
  token: '', id: '', who: '',

  /** Gives what was answered, or throws `{code, why}`; code 0 is no answer at all. */
  ask(method, path, body, wait) {
    return new Promise((ok, no) => {
      const x = new XMLHttpRequest();
      x.open(method, Home.base + path);
      x.timeout = wait || 15000;
      if (Home.token) x.setRequestHeader('Authorization', 'Bearer ' + Home.token);
      if (body) x.setRequestHeader('Content-Type', 'application/json');
      x.onload = () => {
        let j = null;
        try { j = JSON.parse(x.responseText); } catch (e) { /* no JSON: a text */ }
        if (x.status < 300) return ok(j === null ? x.responseText : j);
        if (x.status === 401 && Home.token && j && j.why === 'token') App.gone();
        no({ code: x.status, why: j && j.why || '', wait: j && j.wait });
      };
      x.onerror = x.ontimeout = () => no({ code: 0, why: '' });
      x.send(body ? JSON.stringify(body) : null);
    });
  },
  /** About the library, for whoever watches. */
  media(path, more, method, body) { return Home.ask(method || 'GET', '/media' + path + Home.query(more), body); },
  query(more) {
    const l = ['userId=' + Home.who];
    for (const k in more || {}) if (more[k] != null) l.push(k + '=' + encodeURIComponent(more[k]));
    return '?' + l.join('&');
  },
  list(path, more) { return Home.media(path, more).then(r => r.Items || r); },
  /** An address for the player of the TV, which sends no head. */
  file(path, more) { return Home.base + '/media' + path + Home.query(more) + '&ApiKey=' + Home.token; },
  /** What Home itself wrote as an address. */
  own(url) { return Home.base + '/media' + url + (/[?&]userId=/i.test(url) ? '' : '&userId=' + Home.who); },
  picture(id, kind, tag, wide) { return Home.base + '/media/Items/' + id + '/Images/' + kind + '?tag=' + tag + '&maxWidth=' + wide; },

  /** What everybody here is called, and their PINs. Home gives the records in parts. */
  people() {
    const all = {}, pins = {};
    const part = since => Home.ask('POST', '/v1/sync', { since, set: [] }, 30000).then(r => {
      r.set.forEach(x => {
        const k = x.k.split('|');
        if (k[0] === 'person') all[k[1]] = x.v; else if (k[0] === 'pin') pins[k[1]] = x.v;
      });
      Home.rev = r.rev;
      return r.more ? part(r.rev) : null;
    });
    return part(0).then(() => Object.keys(all).filter(w => all[w]).sort((a, b) => a - b).map(who => ({ who, name: all[who].name, face: all[who].face, color: all[who].color, admin: !!all[who].admin, pin: pins[who] })));
  },
  right(pin, typed) { return Sha.slow(utf8(typed), unhex(pin.salt), 100000).then(h => hex(h) === pin.hash); }
};

// ---- the names of languages; the browsers of these TVs know none

const LANGUAGES = 'en eng English|fr fra fre French|es spa Spanish|de deu ger German|it ita Italian|pt por Portuguese|nl nld dut Dutch|sv swe Swedish|no nor nob Norwegian|da dan Danish|fi fin Finnish|is isl ice Icelandic|pl pol Polish|cs ces cze Czech|sk slk slo Slovak|hu hun Hungarian|ro ron rum Romanian|bg bul Bulgarian|el ell gre Greek|tr tur Turkish|ru rus Russian|uk ukr Ukrainian|sr srp Serbian|hr hrv Croatian|sl slv Slovenian|ar ara Arabic|he heb Hebrew|fa fas per Persian|hi hin Hindi|ta tam Tamil|te tel Telugu|bn ben Bengali|ur urd Urdu|th tha Thai|vi vie Vietnamese|id ind Indonesian|ms msa may Malay|zh zho chi Chinese|ja jpn Japanese|ko kor Korean|ca cat Catalan|eu eus baq Basque|gl glg Galician|la lat Latin|et est Estonian|lv lav Latvian|lt lit Lithuanian|ga gle Irish|cy cym wel Welsh'.split('|').map(l => l.split(' '));
function language(code) {
  const c = (code || '').toLowerCase().split('-')[0], l = LANGUAGES.filter(x => x.indexOf(c) >= 0)[0];
  return !c || c === 'und' ? '' : l ? l[l.length - 1] : c.toUpperCase();
}
/** A sound or subtitles in words: "French, 5.1", "English, for hard of hearing". */
function track(s, n) {
  const l = [language(s.Language) || s.Title || 'Number ' + (n + 1)];
  if (s.Title && l[0] !== s.Title && s.Title.toLowerCase().indexOf(l[0].toLowerCase()) < 0) l.push(s.Title);
  if (s.Channels > 2) l.push(s.Channels - 1 + '.1');
  if (s.IsHearingImpaired) l.push('for hard of hearing');
  if (s.IsForced) l.push('only for other languages');
  return l.join(', ');
}

// ---- a title in words and pictures

const TICKS = 10000000;
const Title = {
  long(i) { return (i.RunTimeTicks || 0) / TICKS; },
  reached(i) { return (i.UserData && i.UserData.PlaybackPositionTicks || 0) / TICKS; },
  seen(i) { return !!(i.UserData && i.UserData.Played); },
  /** S2 E7 */
  number(i) { return i.IndexNumber == null ? '' : (i.ParentIndexNumber != null ? 'S' + i.ParentIndexNumber + ' ' : '') + 'E' + i.IndexNumber; },
  name(i) { return i.Type === 'Episode' ? i.SeriesName || i.Name : i.Name; },
  poster(i, wide) {
    if (i.Type === 'Episode' && i.SeriesPrimaryImageTag) return Home.picture(i.SeriesId, 'Primary', i.SeriesPrimaryImageTag, wide);
    const t = i.ImageTags && i.ImageTags.Primary;
    return t ? Home.picture(i.Id, 'Primary', t, wide) : '';
  },
  still(i, wide) {
    const t = i.ImageTags || {};
    if (t.Primary) return Home.picture(i.Id, 'Primary', t.Primary, wide);
    return t.Thumb ? Home.picture(i.Id, 'Thumb', t.Thumb, wide) : Title.wide(i, wide);
  },
  /** Only a picture of itself: an episode's still, never the show's. */
  own(i, wide) {
    const t = i.ImageTags || {}, b = i.BackdropImageTags || [];
    return b.length ? Home.picture(i.Id, 'Backdrop/0', b[0], wide) : t.Primary ? Home.picture(i.Id, 'Primary', t.Primary, wide) : t.Thumb ? Home.picture(i.Id, 'Thumb', t.Thumb, wide) : '';
  },
  wide(i, wide) {
    if (i.BackdropImageTags && i.BackdropImageTags.length) return Home.picture(i.Id, 'Backdrop/0', i.BackdropImageTags[0], wide);
    return i.ParentBackdropImageTags && i.ParentBackdropImageTags.length ? Home.picture(i.ParentBackdropItemId, 'Backdrop/0', i.ParentBackdropImageTags[0], wide) : '';
  },
  logo(i) { const t = i.ImageTags && i.ImageTags.Logo; return t ? Home.picture(i.Id, 'Logo', t, 800) : ''; },
  /** 2026, adventure, 1 h 48 min; then the star, and from which age. */
  facts(i) {
    const e = el('div', 'facts'), l = [];
    if (i.Type === 'Episode') {
      l.push('Season ' + (i.ParentIndexNumber != null ? i.ParentIndexNumber : 1) + ', episode ' + i.IndexNumber);
      if (i.PremiereDate) l.push(day(i.PremiereDate));
    } else {
      if (i.ProductionYear) l.push(i.ProductionYear);
      if (i.Genres && i.Genres.length) l.push(i.Genres[0].toLowerCase());
    }
    if (i.Type === 'Series' && i.ChildCount) l.push(i.ChildCount + (i.ChildCount === 1 ? ' season' : ' seasons'));
    else if (Title.long(i)) l.push(long(Title.long(i)));
    if (l.length) put(e, el('span', '', l.join(', ')));
    const marks = i.LectusMarks || [];
    if (marks.length) inOrder(marks).slice(0, 4).forEach(m => put(e, markSign(m)));
    else if (i.CommunityRating) { const s = put(el('span', 'star'), icon('star_full', 28), el('span', '', i.CommunityRating.toFixed(1))); s.firstChild.style.color = '#FFC43D'; put(e, s); }
    if (i.OfficialRating) put(e, el('span', 'age', i.OfficialRating));
    return e;
  }
};
