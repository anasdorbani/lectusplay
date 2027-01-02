import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:file_picker/file_picker.dart';
import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import '../auto_backup.dart';
import '../data.dart' hide Source;
import '../engine.dart' show Fit, WordsLook;
import '../faces.dart' show RoundChoice, ringed;
import '../go.dart';
import '../look.dart';
import '../own_lists.dart' show ownListsOf;
import '../outside.dart';
import '../pick.dart' show Folders;
import '../parts.dart';
import '../setup.dart';
import '../subtitles.dart' show Online;
import 'papers.dart';
import '../version.dart';
import 'own_lists.dart' show OwnListsScreen, PlaceIcon, placeMenu;
import 'marks.dart' show Source;
import 'recordings.dart';
import 'channels_pane.dart';
import 'service_groups.dart';
import 'library.dart' show Choice, choose;
import 'services.dart';
import 'sign_in.dart' show Turning;
import '../tapes.dart';
import '../text_size.dart';

Widget _rows(List<Widget> l) => Padding(padding: const EdgeInsets.symmetric(horizontal: 20), child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, spacing: 6, children: l));

/// A row with the values a choice can have: what is kept, and what it is called.
Widget _pick(BuildContext context, String icon, String name, String key, String standard, Map<String, String> all) {
  final lib = LibraryOf.of(context), now = lib.choice(key, standard), called = all[now] ?? all[standard]!;
  return Line(icon, name, value: called, onTap: () async {
    final v = await pick(context, name, [...all.values], called);
    if (v != null) lib.choose(key, all.keys.firstWhere((k) => all[k] == v));
  });
}

/// A row that is on or off. The two words it is kept as differ: 'true' and 'false' came from the TV.
Widget _flip(BuildContext context, String icon, String name, String key, {bool standard = true, String on = 'true', String off = 'false'}) {
  final lib = LibraryOf.of(context), is_ = lib.choice(key, standard ? on : off) == on;
  return Line(icon, name, said: '$name, ${is_ ? 'on' : 'off'}', end: Toggle(is_), onTap: () => lib.choose(key, is_ ? off : on));
}

Map<String, String> _same(Iterable<String> l) => {for (final s in l) s: s};

class PlayerPane extends StatelessWidget {
  const PlayerPane({super.key});
  @override
  Widget build(BuildContext context) => _rows([
    _pick(context, 'forward10', 'A jump goes', 'keys.jump', '10', const {'10': '10 seconds', '30': '30 seconds', '60': '1 minute'}),
    _flip(context, 'following', 'Play the next episode by itself', 'autonext', on: 'On', off: 'Off'),
    _flip(context, 'version', 'A new version is for all episodes', 'everyepisode', on: 'On', off: 'Off'),
    const Rule(8, 8),
    _pick(context, 'languages', 'Language of titles', 'language', 'Any', _same(const ['Any', 'English', 'French', 'Spanish', 'German', 'Italian', 'Portuguese', 'Turkish', 'Arabic'])),
    _pick(context, 'sound', 'Sound language', 'audiolang', '', {'': 'As the film comes', ...Online.languages}),
    if (const {TargetPlatform.linux, TargetPlatform.macOS, TargetPlatform.windows}.contains(defaultTargetPlatform) && !kIsWeb) _flip(context, 'sound', 'Dolby and DTS straight to the amplifier', 'untouched', standard: false, on: 'On', off: 'Off'),
    _pick(context, 'timer', 'Hide the controls after', 'panelhide', '3', const {'3': '3 seconds', '5': '5 seconds', '10': '10 seconds'}),
    _pick(context, 'shape', 'Picture shape', 'shape', 'Fit', _same([for (final f in Fit.values) f.label])),
    const Rule(8, 8),
    _flip(context, 'copy', 'Hide repeats', 'merge'),
    _flip(context, 'star', 'Best quality first', 'best'),
    const Rule(8, 8),
    Line('history', 'Clear history', value: LibraryOf.of(context).people.length > 1 ? LibraryOf.of(context).me.name : '', said: 'Clear history', onTap: () async {
      if (await sure(context, 'Clear history?', 'Films and episodes will start from the beginning again.', 'Clear') && context.mounted) LibraryOf.read(context).clearHistory();
    }),
  ]);
}

class SubtitlesPane extends StatelessWidget {
  const SubtitlesPane({super.key});
  @override
  Widget build(BuildContext context) {
    final lib = LibraryOf.of(context), l = WordsLook(size: lib.choice('subtitles', 'Medium'), color: lib.choice('subcolor', 'White'), back: lib.choice('subback', 'Outline'), place: lib.choice('subplace', 'Low'));
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      Padding(padding: const EdgeInsets.symmetric(horizontal: 20), child: _Sample(l)), const SizedBox(height: 18),
      _rows([
        _pick(context, 'subs', 'Show subtitles', 'sublang', 'off', {'off': 'Off', ...Online.languages}),
        _pick(context, 'type', 'Size', 'subtitles', 'Medium', _same(WordsLook.sizes)),
        _pick(context, 'palette', 'Colour', 'subcolor', 'White', _same(WordsLook.colors)),
        _pick(context, 'square', 'Background', 'subback', 'Outline', _same(WordsLook.backs)),
        _pick(context, 'low', 'Position', 'subplace', 'Low', _same(WordsLook.places)),
      ]),
    ]);
  }
}

/// A line of subtitles as it will look, over a film.
class _Sample extends StatelessWidget {
  const _Sample(this.look);
  final WordsLook look;
  @override
  Widget build(BuildContext context) {
    const black = Color(0xFF000000);
    final t = type(20 * look.scale, 600, look.ink), low = look.place == 'Low', box = look.back == 'Box', line = look.back == 'Outline';
    const words = 'This is how it looks.';
    return ExcludeSemantics(child: ClipRRect(borderRadius: BorderRadius.circular(20), child: SizedBox(height: 180, child: Stack(fit: StackFit.expand, children: [
      const DecoratedBox(decoration: BoxDecoration(gradient: LinearGradient(begin: Alignment.topLeft, end: Alignment.bottomRight, colors: [Color(0xFF39506B), Color(0xFF8A7B6A), Color(0xFF2B2430)]))),
      AnimatedAlign(duration: const Duration(milliseconds: 180), curve: Curves.easeOut, alignment: Alignment(0, low ? .8 : -.8), child: Container(
        padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 3), decoration: BoxDecoration(color: box ? const Color(0xB3000000) : null, borderRadius: BorderRadius.circular(8)),
        child: Stack(children: [
          if (line) Text(words, textAlign: TextAlign.center, style: t.copyWith(color: null, foreground: Paint()..style = PaintingStyle.stroke..strokeWidth = 4..strokeJoin = StrokeJoin.round..color = black)),
          Text(words, textAlign: TextAlign.center, style: look.back == 'Shadow' ? t.copyWith(shadows: const [Shadow(color: black, blurRadius: 5, offset: Offset(0, 2))]) : t),
        ]))),
    ]))));
  }
}

class ChannelsPane extends StatelessWidget {
  const ChannelsPane({super.key});
  @override
  Widget build(BuildContext context) {
    final lib = LibraryOf.of(context);
    // Whoever may not change settings still has their own groups.
    if (!lib.maySet) return const OwnChannelsPane();
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [_rows([
      Line('order', 'Order of channels', value: lib.byName ? 'By name' : 'By number', onTap: () => lib.byName = !lib.byName),
      _pick(context, 'play', 'Start with', 'startwith', 'home', const {'home': 'Home', 'live': 'Live TV', 'channel': 'The last channel'}),
      _flip(context, 'trophy', 'Live TV opens with live events', 'livefirst', on: 'On', off: 'Off'),
      if (lib.groups('live').length > 3) Line('layers', 'Groups', onTap: () => Go.to(context, const GroupsScreen())),
      _pick(context, 'calendar', 'Keep the guide for', 'guideback', '3', const {'1': '1 day back', '3': '3 days back', '7': '7 days back'}),
      if (!kIsWeb || tapes.on) Line('record', 'Recordings', onTap: () => Go.to(context, const RecordingsScreen())),
    ]), const OwnChannelsPane()]);
  }
}

class LookPane extends StatelessWidget {
  const LookPane({super.key});
  @override
  Widget build(BuildContext context) {
    final lib = LibraryOf.of(context), now = Theme8.one.name;
    return _rows([
      SizedBox(height: 56, child: Row(children: [const Ic('palette', color: Hue.soft), const SizedBox(width: 16), Expanded(child: Text('Colour', style: type(17, 600))), Text(now, style: type(15, 500, Hue.dim))])),
      Padding(padding: const EdgeInsets.fromLTRB(4, 0, 4, 14), child: Wrap(spacing: 16, runSpacing: 16, children: [
        for (final e in Theme8.all.entries) RoundChoice(label: e.key, size: 48, chosen: e.key == now, onTap: () { lib.choose('theme', e.key); Theme8.one.use(e.key); },
          child: (on) => DecoratedBox(decoration: ringed(on, 48) ?? const BoxDecoration(), child: Container(width: 48, height: 48, decoration: BoxDecoration(shape: BoxShape.circle, color: e.value))))])),
      _pick(context, 'type', 'Text size', 'textsize', '1', TextSize.all),
      _flip(context, 'play', 'Opening', 'intro', on: 'on', off: 'off'),
    ]);
  }
}

class AccountsPane extends StatelessWidget {
  const AccountsPane({super.key});

  static Widget _logo(String from) => SizedBox(width: 44, child: Center(child: Source(from, height: 18)));

  @override
  Widget build(BuildContext context) {
    final lib = LibraryOf.of(context), set = lib as Setup;
    bool has(String k) => lib.choice(k, '').isNotEmpty;
    // A key is never shown again: another one takes its place, or it is taken away.
    void ask(String title, String at, List<(String, String, bool)> fields) => typed(context, title, [for (final f in fields) (f.$2, '', f.$3)], (l) async {
      if (l.first.isEmpty && l.any((s) => s.isNotEmpty)) return 'Type the key too.';
      final no = await set.useKey(fields.first.$1, l.first);
      if (no != null) return no;
      for (final (i, f) in fields.indexed.skip(1)) { lib.choose(f.$1, l[i]); }
      return null;
    }, words: has(fields.first.$1) ? 'A key is kept here already. A new one takes its place.' : null, gone: has(fields.first.$1) ? 'Remove the key' : '', other: has(fields.first.$1) ? null : ('Get a free key', () => Outside.open(at)));
    Widget key(Widget? logo, String name, String what, String at, List<(String, String, bool)> fields) =>
      Line(null, name, lead: logo ?? const SizedBox(width: 44, child: Center(child: Ic('subs', color: Hue.soft))), value: has(fields.first.$1) ? 'Ready' : what, onTap: () => ask(name, at, fields));
    final signed = has('trakt.token'), ready = has('trakt.id') && has('trakt.secret');
    return _rows([
      _flip(context, 'star', 'Suggestions and reviews', 'discover'),
      const Rule(8, 8),
      if (!kIsWeb) ...[ // Home asks for everybody, without a key
      key(_logo('TMDB'), 'TMDB', 'Pictures, trailers, reviews', 'https://www.themoviedb.org/settings/api', const [('tmdb.key', 'API key', false)]),
      key(const SizedBox(width: 44, child: Center(child: Ic('star', color: Hue.soft))), 'OMDb', 'Marks', 'https://www.omdbapi.com/apikey.aspx', const [('omdb.key', 'API key', false)])],
      Line(null, 'Trakt', lead: const PlaceIcon('trakt'), value: signed ? 'Signed in' : ready ? 'Sign in' : 'Lists and what you watch', onTap: () async {
        if (signed) return placeMenu(context, 'trakt', set.traktLeave);
        if (!ready) {
          await typed(context, 'Trakt', const [('Client ID', '', false), ('Client secret', '', true)], (l) async {
            if (l.any((s) => s.isEmpty)) return 'Both are needed.';
            lib.choose('trakt.id', l[0]); lib.choose('trakt.secret', l[1]);
            return null;
          }, other: ('Get them for free', () => Outside.open('https://trakt.tv/oauth/applications')));
          if (!context.mounted || !has('trakt.id')) return;
        }
        if (context.mounted) await panel<void>(context, 'Sign in to Trakt', (_) => TraktCode(set.traktSign, set.traktTry));
      }),
      if (ownListsOf(lib) case final own?) ...[
        Line(null, 'Simkl', lead: const PlaceIcon('simkl'), value: has('simkl.token') ? 'Signed in' : has('simkl.id') ? 'Sign in' : 'Lists and what you watch', onTap: () async {
          if (has('simkl.token')) return placeMenu(context, 'simkl', own.simklLeave);
          if (!has('simkl.id')) {
            await typed(context, 'Simkl', const [('Client ID', '', false)], (l) async {
              if (l[0].isEmpty) return 'Type the client ID.';
              lib.choose('simkl.id', l[0]);
              return null;
            }, other: ('Get one for free', () => Outside.open('https://simkl.com/settings/developer/')));
            if (!context.mounted || !has('simkl.id')) return;
          }
          if (context.mounted) await panel<void>(context, 'Sign in to Simkl', (_) => TraktCode(own.simklSign, own.simklTry));
        }),
        key(const PlaceIcon('mdblist'), 'MDBList', 'Lists and what you watch', 'https://mdblist.com/preferences/', const [('mdblist.key', 'API key', false)]),
        Line(null, 'Your lists', lead: const PlaceIcon('list'), value: switch (own.onHome.length) { 0 => 'As rows of Home', final n => '$n on Home' }, onTap: () => Go.to(context, const OwnListsScreen()), end: const Ic('right', size: 20, color: Hue.dim)),
      ],
      if (!kIsWeb) ...[const Rule(8, 8),
      key(null, 'OpenSubtitles', 'Find subtitles', 'https://www.opensubtitles.com/consumers', const [('os.key', 'API key', false), ('os.user', 'Username', false), ('os.pass', 'Password', true)]),
      key(null, 'SubDL', 'Find subtitles', 'https://subdl.com/panel/api', const [('subdl.key', 'API key', false)])],
    ]);
  }
}

/// The code to type at Trakt or Simkl; closes by itself once that is done.
class TraktCode extends StatefulWidget {
  const TraktCode(this.ask, this.tried, {super.key});
  final Future<TraktSign> Function() ask;
  final Future<bool> Function(TraktSign) tried;
  @override
  State<TraktCode> createState() => _TraktState();
}

class _TraktState extends State<TraktCode> {
  TraktSign? sign;
  String wrong = '';
  Timer? again;
  late DateTime until;

  @override
  void initState() { super.initState(); _ask(); }
  @override
  void dispose() { again?.cancel(); super.dispose(); }

  Future<void> _ask() async {
    setState(() { sign = null; wrong = ''; });
    try {
      final s = await widget.ask();
      if (!mounted) return;
      until = DateTime.now().add(s.lasts);
      setState(() => sign = s);
      _wait();
    } catch (e) { if (mounted) setState(() => wrong = whyNot(e)); }
  }

  void _wait() => again = Timer(sign!.every, () async {
    try {
      if (await widget.tried(sign!)) { if (mounted) Navigator.pop(context); return; }
      if (!mounted) return;
      if (DateTime.now().isAfter(until)) { setState(() => wrong = 'That code ran out.'); } else { _wait(); }
    } catch (e) { if (mounted) setState(() => wrong = whyNot(e)); }
  });

  @override
  Widget build(BuildContext context) => Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: wrong.isNotEmpty ? [
    Semantics(liveRegion: true, child: Text(wrong, style: type(16, 500, Hue.bright, 22))), const SizedBox(height: 26), primary('Try again', _ask),
  ] : sign == null ? const [SizedBox(height: 120, child: Center(child: Turning()))] : [
    Text('Open ${sign!.address.replaceFirst(RegExp('^https?://'), '')} and type this code.', style: type(16, 500, Hue.bright, 22)), const SizedBox(height: 18),
    FittedBox(child: SelectableText(sign!.code, style: type(44, 700, const Color(0xFFFFFFFF), 54, 4))), const SizedBox(height: 26),
    primary('Open the page', () => Outside.open(sign!.address)),
  ]);
}

/// Where a backup is written and read: the system's own window. The tests put something else in its place.
abstract final class BackupFile {
  static Future<bool> Function(String name, String text) save = (name, text) async => await FilePicker.saveFile(fileName: name, bytes: utf8.encode(text), mimeType: 'application/json') != null;
  static Future<Uint8List?> Function() open = () async {
    final any = !kIsWeb && (Platform.isAndroid || Platform.isIOS);
    final f = await FilePicker.pickFile(type: any ? FileType.any : FileType.custom, allowedExtensions: any ? null : const ['json', 'locked']);
    return f?.readAsBytes();
  };
}

class BackupPane extends StatelessWidget {
  const BackupPane({super.key});

  Future<void> _save(BuildContext context, Setup lib, DateTime now) async {
    String two(int n) => '$n'.padLeft(2, '0');
    try {
      final ok = await BackupFile.save('lectusplay-${now.year}-${two(now.month)}-${two(now.day)}.json', lib.backup());
      if (ok && context.mounted) say(context, 'Backup saved.');
    } catch (_) { if (context.mounted) say(context, 'The backup could not be saved there.'); }
  }

  Future<void> _open(BuildContext context, Setup lib, Future<Uint8List?> Function() from, {String password = ''}) async {
    try {
      final file = await from();
      if (file == null || !context.mounted) return;
      final text = await AutoBackup.read(file, password, (tries) async {
        String? open;
        if (context.mounted) await typed(context, 'This backup is locked', const [('Its password', '', true)], (l) async => (open = await tries(l.first)) == null ? 'That is not its password.' : null, button: 'Open it');
        return open;
      });
      if (text == null || !context.mounted || !await sure(context, 'Use this backup?', 'It takes the place of the services, people, lists and settings that are here now.', 'Use it')) return;
      await lib.restore(text);
      Theme8.one.use((lib as Library).choice('theme', 'Purple'));
      if (context.mounted) say(context, 'Everything is back.');
    } on FormatException { if (context.mounted) say(context, 'This is not a backup of LectusPlay.'); } on String catch (s) { if (context.mounted) say(context, s); } catch (_) { if (context.mounted) say(context, 'The file could not be read.'); }
  }

  /// Where to, then the password, then the first one is made at once.
  Future<void> _begin(BuildContext context, AutoBackup auto) async {
    final phone = Platform.isAndroid, apple = Platform.isIOS;
    final n = await choose(context, title: 'Where should it go?', choices: [
      phone ? const Choice('A file', icon: 'save', note: 'On this device or in Google Drive') : Choice('A folder', icon: 'folder', note: apple ? 'Also in iCloud Drive' : 'Also one that Google Drive, iCloud or Dropbox keeps'),
      const Choice('A server with WebDAV', icon: 'server', note: 'Nextcloud, or a disk at home'),
    ]);
    if (n == null || !context.mounted) return;
    Map<String, String>? to;
    if (n == 0) {
      try {
        if (phone) {
          final f = await FileShelf.choose();
          if (f != null) to = {'where': 'file', 'uri': f.uri, 'place': f.name};
        } else {
          final f = await Folders.one.choose(write: true);
          if (f != null) to = {'where': 'folder', 'path': f.path, 'mark': f.mark, 'place': f.path.split(RegExp(r'[/\\]')).last};
        }
      } catch (_) { if (context.mounted) say(context, 'This place cannot be used.'); return; }
    } else {
      await typed(context, 'A server with WebDAV', const [('Address of the folder', '', false), ('Name', '', false), ('Password', '', true)], (l) async {
        final u = Uri.tryParse(l[0].contains('://') ? l[0] : 'https://${l[0]}');
        if (u == null || u.host.isEmpty || !const {'http', 'https'}.contains(u.scheme)) return 'This is not an address.';
        await DavShelf('$u', l[1], l[2]).all();
        to = {'where': 'dav', 'url': '$u', 'user': l[1], 'pass': l[2], 'place': u.host};
        return null;
      }, button: 'Next', words: 'A folder on it that is there already.', keyboard: TextInputType.url);
    }
    if (to == null || !context.mounted) return;
    Future<String?> start(String p) async {
      if (p.isNotEmpty && p.length < 8) return 'It needs 8 characters or more.';
      await auto.begin(to!, password: p);
      return null;
    }
    await typed(context, 'A password for the backup', const [('Password', '', true)], (l) => start(l.first), button: 'Start', words: 'Your logins are in it. With a password nobody else can open it, and nobody can help when you forget it. Leave it empty for none.');
    if (context.mounted && auto.on) say(context, 'The first backup is made.');
  }

  List<Widget> _auto(BuildContext context, AutoBackup a, Setup lib, DateTime now) => [
    if (!a.on) Line('sync', 'Automatic backup', value: 'Off', onTap: () => _begin(context, a)) else ...[
      Line('sync', 'Automatic backup', value: a.weekly ? 'Every week' : 'Every day', onTap: () async {
        final n = await choose(context, title: 'How often?', on: a.weekly ? 1 : 0, choices: const [Choice('Every day'), Choice('Every week')]);
        if (n != null) a.often(week: n == 1);
      }),
      Line('check', 'Make one now', value: switch (a.last) { final d? => ago(now.difference(d)), _ => '' }, end: a.busy ? const SizedBox(width: 24, height: 24, child: Turning()) : null, onTap: a.busy ? null : () async {
        try { await a.run(); if (context.mounted) say(context, 'Backup saved.'); } catch (e) { if (context.mounted) say(context, whyNot(e)); }
      }),
      Line('reload', 'Put one back', onTap: () async {
        try {
          final all = await a.all();
          if (!context.mounted) return;
          if (all.isEmpty) return say(context, 'There is no backup yet.');
          final n = all.length == 1 ? 0 : await choose(context, title: 'Which one?', choices: [for (final f in all) Choice(f.replaceFirst('LectusPlay ', '').replaceFirst(RegExp(r'\.\w+$'), '').replaceAll('.', ':'))]);
          if (n != null && context.mounted) await _open(context, lib, () => a.get(all[n]), password: a.password);
        } catch (e) { if (context.mounted) say(context, whyNot(e)); }
      }),
      Line('remove', 'Stop making backups', onTap: () async { if (await sure(context, 'Stop making backups?', 'Those that are there stay.', 'Stop')) a.off(); }),
      Padding(padding: const EdgeInsets.only(top: 6), child: Text(a.problem.isNotEmpty ? a.problem : 'They go to ${a.place}${a.hasPassword ? ', locked with your password' : ', without a password'}.', style: type(15, 500, a.problem.isNotEmpty ? Hue.wait : Hue.dim, 21))),
    ],
    const Rule(8, 8),
  ];

  @override
  Widget build(BuildContext context) {
    final lib = LibraryOf.of(context), set = lib as Setup, auto = kIsWeb ? null : AutoBackup.one;
    return ListenableBuilder(listenable: auto ?? const AlwaysStoppedAnimation(0), builder: (context, _) => _rows([
      if (auto != null) ..._auto(context, auto, set, lib.now),
      Line('save', 'Save a backup', onTap: () => _save(context, set, lib.now)),
      Line('folder', 'Open a backup', value: 'Also one of the TV', said: 'Open a backup', onTap: () => _open(context, set, BackupFile.open)),
      Padding(padding: const EdgeInsets.only(top: 10), child: Text('A file you save here has your passwords in it, so keep it to yourself.', style: type(15, 500, Hue.dim, 21))),
    ]));
  }
}

class AboutPane extends StatefulWidget {
  const AboutPane({super.key});
  @override
  State<AboutPane> createState() => _AboutState();
}

class _AboutState extends State<AboutPane> {
  bool busy = false;
  Future<void> _look() async {
    if (busy) return;
    setState(() => busy = true);
    var words = 'This is the newest version.';
    try {
      // The notice about it stands over the first page.
      if (await (LibraryOf.read(context) as Setup).lookForNew()) { if (mounted) Navigator.of(context).popUntil((r) => r.isFirst); return; }
    } catch (_) { words = 'No answer. Try again later.'; }
    if (mounted) { setState(() => busy = false); say(context, words); }
  }

  @override
  Widget build(BuildContext context) => _rows([
    Padding(padding: const EdgeInsets.only(top: 4, bottom: 14), child: Row(crossAxisAlignment: CrossAxisAlignment.end, children: [const Flexible(child: FittedBox(child: Logo(height: 40))), const SizedBox(width: 14), Text(version, style: type(17, 500, Hue.soft))])),
    // There the store does it, and a page is as new as its Home.
    if (!kIsWeb && defaultTargetPlatform != TargetPlatform.iOS && !Outside.receipt) ...[
      Line('reload', 'Look for a new version', onTap: busy ? null : _look, end: busy ? const SizedBox(width: 24, height: 24, child: Turning()) : null),
      _flip(context, 'bell', 'Tell me about new versions', 'updates'),
    ],
    if (kIsWeb) Line('open', 'Get the apps', value: 'TV, phone, computer', said: 'Get the apps', onTap: () => Outside.open('${Uri.base.resolve('/get')}')),
    Line('info', 'Terms of use', said: 'Terms of use', onTap: () => showPaper(context, 'terms')),
    Line('lock', 'Privacy', said: 'Privacy', onTap: () => showPaper(context, 'privacy')),
    Line('list', 'Licences', value: 'MIT', said: 'Licences', onTap: () => showLicensePage(context: context, applicationName: 'LectusPlay', applicationVersion: version, applicationLegalese: 'MIT licence', useRootNavigator: true)),
    Padding(padding: const EdgeInsets.only(top: 10), child: Text(
      'LectusPlay comes empty. Add only what you have the right to watch. ${kIsWeb ? 'Playback uses hls.js and mpegts.js (Apache 2.0)' : 'Playback uses mpv and FFmpeg (LGPL 3), on Android Media3 (Apache 2.0)'}. Icons by Lucide (ISC). This application uses TMDB and the TMDB APIs but is not endorsed, certified, or otherwise approved by TMDB. '
      'Suggestions, marks and critics’ words come from Wikidata (CC0), Wikipedia (CC BY-SA 4.0) and TVmaze (CC BY-SA 4.0).', style: type(15, 500, Hue.dim, 22))),
  ]);
}
