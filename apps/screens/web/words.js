'use strict';
// Subtitles, drawn by the page itself: the TVs draw their own small, and each year of them otherwise.

/** The lines of a WebVTT file: [{from, to, text}], by time. */
function readWords(text) {
  const time = t => t.split(':').reduce((s, p) => s * 60 + parseFloat(p.replace(',', '.')), 0), all = [];
  text.replace(/\r\n?/g, '\n').split(/\n{2,}/).forEach(block => {
    const l = block.split('\n'), at = l.findIndex(x => x.indexOf('-->') > 0);
    if (at < 0) return;
    const p = l[at].split('-->'), from = time(p[0].trim()), to = time(p[1].trim().split(/\s/)[0]);
    const words = l.slice(at + 1).join('\n').replace(/<[^>]*>|\{\\[^}]*\}/g, '').replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&nbsp;/g, ' ').replace(/&(lrm|rlm);/g, '').replace(/&amp;/g, '&').trim();
    if (words && to > from) all.push({ from, to, text: words });
  });
  return all.sort((a, b) => a.from - b.from);
}

class Words {
  constructor(e) { this.e = e; this.l = []; this.now = ''; this.asked = 0; }
  /** From an address; '' for none. */
  load(url) {
    const n = ++this.asked;
    this.l = []; this.show(0);
    if (!url) return;
    const x = new XMLHttpRequest();
    x.open('GET', url);
    x.onload = () => { if (n === this.asked && x.status === 200) this.l = readWords(x.responseText); };
    x.send();
  }
  show(at) {
    const t = this.l.filter(w => w.from <= at && at < w.to).map(w => w.text).join('\n');
    if (t !== this.now) { this.now = t; this.e.textContent = t; }
  }
}
