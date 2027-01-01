import 'data.dart';

/// What the pages of Settings ask for, besides [Library]. `LibraryOf.of(context) as Setup`.
abstract interface class Setup {
  /// A service's own categories, also those that are left out.
  Future<List<Sort>> sorts(int service);

  /// The keys of categories that are left out everywhere.
  Set<String> get leftOut;
  void leaveOut(Map<String, bool> out);

  void rename(int service, String name);

  /// The person's own link for the guide, or ''. One sentence comes back when nothing could be read from it.
  String guideLink(int service);
  Future<String?> useGuide(int service, String link);

  /// Its fastest address is looked for by itself; choosing one by hand ends that.
  bool fastest(int service);
  void useFastest(int service, bool on);
  String addressNow(int service);
  void useAddress(int service, String url);

  /// Null when the key works, else what to say. An empty one is taken away.
  Future<String?> useKey(String name, String key);

  /// What to type at Trakt; one sentence is thrown when that is not possible.
  Future<TraktSign> traktSign();

  /// True once the code was typed. Throws a sentence when it never will be.
  Future<bool> traktTry(TraktSign sign);
  void traktLeave();

  /// Looks for a new version of the app now. True when there is one: it is in [Library.fresh] then.
  Future<bool> lookForNew();

  /// Everything the person set up, in one text that the TV app reads too; it has the passwords in it.
  String backup();

  /// Takes the place of what is there. Throws a [FormatException] and changes nothing when it is not a backup.
  Future<void> restore(String text);
}

class Sort {
  const Sort(this.key, this.kind, this.name, {this.language = '', this.groups = const [], this.count = 0, this.adult = false});

  /// "service:kind:id"; [kind] 0 channels, 1 movies, 2 shows.
  final String key;
  final int kind, count;
  final String name, language;
  final List<String> groups;
  final bool adult;
}

class TraktSign {
  const TraktSign(this.device, this.code, this.address, this.every, this.lasts);
  final String device, code, address;
  final Duration every, lasts;
}

/// Choices that are never shown, sent to other devices, or part of the settings that are kept together: keys and what they lead to.
const secrets = {'tmdb.key', 'omdb.key', 'trakt.id', 'trakt.secret', 'trakt.token', 'trakt.refresh', 'trakt.until', 'mdblist.key', 'simkl.id', 'simkl.token', 'simkl.refresh', 'simkl.until', 'os.key', 'os.user', 'os.pass', 'subdl.key'};
