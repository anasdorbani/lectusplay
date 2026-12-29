import 'package:flutter_test/flutter_test.dart' hide Skip;
import 'package:lectusplay/skip.dart';

const _min = 60000, _long = 45 * _min;
List<Chapter> _list(List<(int, String)> l) => [for (final (at, n) in l) Chapter(Duration(milliseconds: at), n)];

/// The same cases as PartsTest of the TV app.
void main() {
  test('chapter names', () {
    for (final (k, all) in [
      (Skip.intro, ['Intro', 'INTRO', 'Opening', 'OP', 'OP1', 'NCOP', 'Opening Credits', 'Main Titles', 'Title Sequence', '02 - Intro', 'Chapter 2: Opening', 'Générique']),
      (Skip.recap, ['Recap', 'Previously on The Keeper’s Log', 'Previously', 'Last time on']),
      (Skip.credits, ['Credits', 'End Credits', 'Ending', 'ED', 'ED 2', 'Outro', 'Closing credits', 'Abspann']),
      (null, ['', 'Chapter 1', 'Part A', '3', 'The opening of the vault', 'Introduction to magic', 'Operation', 'Ed and Nancy', 'Happy ending?!  maybe', 'Preview', 'The End of the road', 'Edition']),
    ]) { for (final n in all) { expect(Part.named(n), k, reason: n); } }
  });

  test('only believable chapters', () {
    expect('${Part.chapters(_list([(0, 'Recap'), (40000, 'Intro'), (130000, 'Part A'), (43 * _min, 'Credits')]), _long)}', '[recap:0-40000, intro:40000-130000, credits:2580000-2700000]');
    expect('${Part.chapters(_list([(-23, 'Previously on'), (11977, 'Opening'), (44977, 'Chapter 1')]), _long)}', '[recap:0-11977, intro:11977-44977]');
    expect(Part.chapters(_list([(0, 'Opening'), (20 * _min, 'The heist')]), 100 * _min), isEmpty);
    expect(Part.chapters(_list([(0, 'Credits'), (_min, 'Film')]), _long), isEmpty);
    expect(Part.chapters(_list([(0, 'Intro')]), 0), isEmpty);
  });

  test('times a service sends, as the core writes them', () {
    expect('${Part.sent('introstart=62\nintroend=00:02:30\ncreditsstart=2580', _long)}', '[intro:62000-150000, credits:2580000-2700000]');
    expect('${Part.sent('skipintrostart=62000\nskipintroend=150000', 200000)}', '[intro:62000-150000]');
    expect('${Part.sent('recapstarttime=0\nrecapendtime=30.0', _long)}', '[recap:0-30000]');
    expect('${Part.sent('introendms=90000', _long)}', '[intro:0-90000]');
    for (final s in ['', 'credits=12', 'introstart=\nintroend=', 'nonsense']) { expect(Part.sent(s, _long), isEmpty, reason: s); }
  });

  test('the first source wins, for each kind by itself', () {
    final file = Part.chapters(_list([(10000, 'Intro'), (70000, 'Film')]), _long), marked = Part.marked('20-50', '0-9', '95', _long), l = Part.choose([file, const [], marked]);
    expect('$l', '[intro:10000-70000, recap:0-9000, credits:2605000-2700000]');
    expect(Part.marked('20', '', '', _long), isEmpty);
    expect((Part.at(l, 10000)?.kind, Part.at(l, 69000), Part.at(l, 100000)), (Skip.intro, null, null));
    expect([Part.tail(_long), Part.tail(24 * _min), Part.tail(50000)], [30000, 28800, 8000]);
  });
}
