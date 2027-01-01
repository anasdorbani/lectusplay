import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/version_pick.dart';

void main() {
  test('what is worth a mark beside the facts', () {
    List<String> of(String s) => VersionWords.marks(Version('1', s));
    expect(of('English, 4K HDR'), ['4K', 'HDR']);
    expect(of('4K Dolby Vision, HEVC'), ['4K', 'Dolby Vision']);
    expect([of('Full HD'), of('Version'), of('HDRip'), VersionWords.marks(null)], everyElement(isEmpty));
  });
}
