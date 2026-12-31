import 'package:flutter/foundation.dart';

import 'data.dart';
import 'home_sync.dart';
import 'shelf.dart';

/// Which places the one with the heart has beside My list: only those in which Home has something for this person.
final yours = Yours();

class Yours extends ChangeNotifier {
  /// `music`, `photos`, `books`, `podcasts`, in the order they stand in.
  List<String> kinds = const [];
  static const all = ['music', 'photos', 'books', 'podcasts'];
  static const names = {'list': 'My list', 'music': 'Music', 'photos': 'Photos', 'books': 'Books', 'podcasts': 'Podcasts'};

  /// Their icons in the menu at the left.
  static const icons = {'music': 'music', 'photos': 'image', 'books': 'book', 'podcasts': 'mic'};

  /// What the place with the heart is called.
  String get name => kinds.isEmpty ? 'My list' : 'Yours';

  static const _old = Duration(minutes: 5);
  Library? _lib;
  Homes? _home;
  String _for = '';
  DateTime? _when;
  bool _busy = false;

  /// Asks Home when the person or Home is another one, or the answer is an old one. What was there last is shown at once.
  void look(Library lib, Homes home) {
    if (!identical(home, _home)) { _home?.removeListener(_again); _home = home..addListener(_again); }
    _lib = lib;
    final now = home.joined ? '${lib.me.id} ${home.address}' : '';
    if (now != _for) {
      _for = now; _when = null;
      final kept = now.isEmpty ? '' : lib.choice('shelf', '');
      _put([for (final k in all) if (kept.split(' ').contains(k)) k]);
    }
    if (now.isEmpty || _busy || _when != null && DateTime.now().difference(_when!) < _old) return;
    _ask(lib, home, now);
  }

  void _again() { if (_lib case final l? when _home != null && !_home!.away) look(l, _home!); }

  Future<void> _ask(Library lib, Homes home, String who) async {
    _busy = true;
    _when = DateTime.now(); // also after a refusal, so that nobody asks without end
    try {
      final k = await atHome(lib, home).kinds(admin: lib.me.admin);
      if (who != _for) return;
      final l = [for (final x in all) if (k.contains(x) || x == 'books' && k.contains('audiobooks')) x];
      if (lib.choice('shelf', '') != l.join(' ')) lib.choose('shelf', l.join(' '));
      _put(l);
    } catch (_) {
      // What was there last stays, its pages say themselves that Home does not answer; and it is asked again soon, not after minutes.
      _when = DateTime.now().subtract(_old - const Duration(seconds: 15));
    } finally {
      _busy = false;
      if (who != _for) _again();
    }
  }

  // Never while a page is being built.
  void _put(List<String> l) { if (listEquals(l, kinds)) return; kinds = l; Future<void>.microtask(notifyListeners); }

  @visibleForTesting
  void forget() { _home?.removeListener(_again); _home = null; _lib = null; _for = ''; _when = null; kinds = const []; }
}
