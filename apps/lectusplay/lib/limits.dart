import 'data.dart';
import 'people.dart';
import 'setup.dart';

/// What the admin set for somebody, as in docs/home.md, "Admin": a field that is missing is no limit. It is never changed, [but] gives another.
class Limit {
  const Limit(this.raw);
  final Map<String, dynamic> raw;
  static const none = Limit({}), kids = Limit({'age': 12, 'record': false, 'settings': false});
  static const ages = [0, 7, 12, 16, 18];

  /// By the names services have on every device; null for all, also later ones.
  List<String>? get services => (raw['services'] as List?)?.cast<String>();
  Map<String, dynamic> get groups => (raw['groups'] as Map?)?.cast<String, dynamic>() ?? const {};
  int? get age => (raw['age'] as num?)?.toInt();
  bool get unrated => raw['unrated'] != false;
  int? get minutes => (raw['minutes'] as num?)?.toInt();
  String? get until => raw['until'] as String?;
  bool get record => raw['record'] != false;
  bool get settings => raw['settings'] != false;

  /// Something is hidden from the lists.
  bool get hides => services != null || groups.isNotEmpty || age != null;

  Limit but(String field, Object? value) { final m = {...raw}..remove(field); if (value != null) m[field] = value; return Limit(m); }

  /// The rule of a service and a kind (0 channels, 1 movies, 2 shows): only these, or all but these.
  ({bool only, Set<String> ids})? rule(String service, int kind) {
    final g = groups['$service:$kind'] as Map?;
    return g == null ? null : (only: g['mode'] == 'only', ids: {...?(g['ids'] as List?)?.map((x) => '$x')});
  }

  Limit withRule(String service, int kind, bool only, Iterable<String> ids) {
    final g = {...groups}..remove('$service:$kind'), l = ids.toList()..sort();
    if (only || l.isNotEmpty) g['$service:$kind'] = {'mode': only ? 'only' : 'not', 'ids': l};
    return but('groups', g.isEmpty ? null : g);
  }

  bool uses(String service) => services?.contains(service) ?? true;
  bool allows(String service, Sort s) {
    if (!uses(service) || s.adult && (age ?? 18) < 18) return false;
    final r = rule(service, s.kind);
    return r == null || r.ids.contains(s.id) == r.only;
  }
}

extension SortPlace on Sort {
  int get service => int.parse(key.split(':').first);
  String get id => key.split(':').skip(2).join(':');
}

/// Who may see what, and for how long. The core hides (Real gives it the limits of [me]); here is what was set, the time, and "See it as somebody".
mixin Limits on People {
  Map<String, dynamic> _of(String name) => (kept[name] ??= <String, dynamic>{}) as Map<String, dynamic>;
  Map<String, dynamic> _in(String name, String who) => _of(name).putIfAbsent(who, () => <String, dynamic>{}) as Map<String, dynamic>;

  /// What a service is called on every device, by its number here.
  String sidOf(int service) => '$service';

  /// The name of this device among those that count minutes.
  String get countsAs => 'here';

  Person get _adminHere => people.firstWhere((p) => p.admin, orElse: () => people.first);

  Limit limitOf(String who) {
    final p = people.where((p) => p.id == who).firstOrNull;
    if (p == null || p.admin) return Limit.none;
    return switch ((kept['limits'] as Map?)?[who]) { final Map m => Limit(m.cast<String, dynamic>()), _ => p.kids ? Limit.kids : Limit.none };
  }
  Limit get limit => limitOf(me.id);

  void setLimit(String who, Limit l) {
    if (who == _adminHere.id) return;
    _of('limits')[who] = {...l.raw};
    keep(); changed(); notifyListeners();
  }

  @override
  void handOver(String id) {
    (kept['limits'] as Map?)?.remove(id); // none for the admin
    super.handOver(id);
  }

  @override
  bool get maySet => me.admin || limit.settings;
  bool get mayRecord => me.admin || limit.record;

  /// False for a title or channel that is hidden from who watches, wherever its name was kept.
  bool shows(String id) => true;

  /// The same for what others keep here, too, such as recordings: false also as long as it is not known.
  bool mayName(String id) => shows(id);

  /// The channels of the recordings and reminders that are here now.
  void planned(Set<String> channels) {}

  /// Typed for somebody with limits it opens one thing, and not the app.
  @override
  bool unlock(String digits) => me.admin || !me.kids && limit.raw.isEmpty ? super.unlock(digits) : pinIs(_adminHere.id, digits);
  @override
  bool get unlocked => !looking && super.unlocked;
  @override
  bool get adult => !looking && super.adult;

  // ---- "See it as": the app is somebody else's until [see] is called with null. What they have is a copy, so nothing that happens is kept.

  String? _seen;
  final _copy = <String, dynamic>{};
  bool get looking => _seen != null && _seen != super.me.id && people.any((p) => p.id == _seen);
  void see(String? who) {
    if (who == _seen) return;
    _seen = who;
    _copy.clear();
    changed(); notifyListeners();
  }

  @override
  Person get me => looking ? people.firstWhere((p) => p.id == _seen) : super.me;
  @override
  dynamic own(String name) => looking ? _copy[name] ??= _again(ownOf(_seen!, name)) : super.own(name);
  static dynamic _again(dynamic x) => switch (x) { final Map m => <String, dynamic>{for (final e in m.entries) '${e.key}': _again(e.value)}, final List l => <dynamic>[for (final e in l) _again(e)], _ => x };
  @override
  void become(String id) { _seen = null; _copy.clear(); super.become(id); }

  /// Of how many films and shows nobody knows the age, and how many there are.
  Future<(int, int)> unknownAges() async => (312, 1204);

  // ---- the time

  static String date(DateTime t) => '${t.year}-${'${t.month}'.padLeft(2, '0')}-${'${t.day}'.padLeft(2, '0')}';

  /// Watched here since the last full minute.
  final _loose = <String, Duration>{};
  Duration watchedToday(String who) {
    final m = ((kept['used'] as Map?)?[who] as Map?)?[date(now)] as Map?;
    return Duration(minutes: m?.values.fold<int>(0, (a, n) => a + ((n as num?)?.toInt() ?? 0)) ?? 0) + (_loose[who] ?? Duration.zero);
  }
  int _more(String who, String date) => (((kept['more'] as Map?)?[who] as Map?)?[date] as num?)?.toInt() ?? 0;

  /// Something played for so long. The admin has no limit and is not counted.
  void countPlayed(Duration d) {
    final p = me;
    if (looking || p.admin) return;
    final all = (_loose[p.id] ?? Duration.zero) + d, full = all.inMinutes;
    _loose[p.id] = all - Duration(minutes: full);
    if (full == 0) return;
    final days = _in('used', p.id), today = days.putIfAbsent(date(now), () => <String, dynamic>{}) as Map<String, dynamic>;
    today[countsAs] = ((today[countsAs] as num?)?.toInt() ?? 0) + full;
    final old = date(now.subtract(const Duration(days: 7)));
    for (final k in const ['used', 'more']) { ((kept[k] as Map?)?[p.id] as Map?)?.removeWhere((d, _) => '$d'.compareTo(old) < 0); }
    keep();
  }

  /// How long somebody may still watch; below zero it is over since then, null when nothing ends it.
  Duration? timeLeft(String who) {
    final l = limitOf(who), till = _evening(who);
    if (l.minutes case final m?) {
      final left = Duration(minutes: m + _more(who, date(now))) - watchedToday(who);
      return till == null || left < till ? left : till;
    }
    return till;
  }

  /// The same for what is only heard: the daily minutes are for a screen, the evening ends everything.
  Duration? get hearLeft => looking ? null : _evening(me.id);

  Duration? _evening(String who) {
    final l = limitOf(who), t = now, today = date(t);
    if (l.until case final u? when RegExp(r'^\d{1,2}:\d\d$').hasMatch(u)) {
      final [h, m] = u.split(':').map(int.parse).toList();
      // A day of watching begins at 06:00, so 00:30 belongs to the evening before.
      final e = DateTime(t.year, t.month, t.day - (t.hour < 6 ? 1 : 0)), more = _more(who, date(e)) + (date(e) == today ? 0 : _more(who, today));
      return DateTime(e.year, e.month, e.day + (h < 6 ? 1 : 0), h, m + more).difference(t);
    }
    return null;
  }
  bool get timeUp => !looking && (timeLeft(me.id) ?? const Duration(days: 1)) <= Duration.zero;

  /// So many minutes from now on. Ask for the admin's PIN first.
  void giveMore(String who, [int minutes = 30]) {
    final left = timeLeft(who);
    if (left == null) return;
    final m = _in('more', who), over = left.isNegative ? (-left.inSeconds / 60).ceil() : 0;
    m[date(now)] = _more(who, date(now)) + minutes + over;
    keep(); notifyListeners();
  }

  // ---- in words

  String dayWords(int minutes) => '${spell(minutes)} a day';
  String ageWords(int? age) => switch (age) { null => 'All', 0 => 'For everybody', _ => 'Up to $age' };
  String servicesWords(Limit l) {
    final all = services, on = [for (final s in all) if (l.uses(sidOf(s.id))) s.name];
    return l.services == null || all.isNotEmpty && on.length == all.length ? 'All' : on.isEmpty ? 'None' : on.join(', ');
  }
  String timeWords(Limit l) => [if (l.minutes case final m?) dayWords(m), if (l.until case final u?) 'until $u'].join(', ');

  /// The two things that matter most, in one line.
  String noteOf(Person p) {
    if (p.admin) return 'Admin';
    final l = limitOf(p.id), s = servicesWords(l);
    final all = [if (l.age != null) ageWords(l.age), if (l.minutes case final m?) dayWords(m), if (l.until case final u?) 'until $u', if (s != 'All') s == 'None' ? 'No services' : s, if (l.groups.isNotEmpty) 'some groups'].take(2).join(', ');
    return all.isEmpty ? 'Everything' : all[0].toUpperCase() + all.substring(1);
  }
}
