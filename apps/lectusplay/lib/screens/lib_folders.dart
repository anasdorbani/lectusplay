import 'package:material_ui/material_ui.dart';

import '../data.dart';
import '../faces.dart';
import '../go.dart';
import '../library_admin.dart';
import '../limits.dart';
import '../look.dart';
import '../parts.dart';
import 'admin.dart' show FacesOf, changeLimit;
import 'care_parts.dart';
import 'lib_add.dart';
import 'lib_need.dart';
import 'lib_parts.dart';
import 'moving.dart';
import 'services.dart';
import 'sign_in.dart' show Turning;

/// Settings, Library: the folders of the home, what they hold and who sees them, and what still needs somebody.
class LibraryPane extends StatelessWidget {
  const LibraryPane({super.key});

  static const _soon = Duration(seconds: 3);

  @override
  Widget build(BuildContext context) => CarePane<LibraryNow>(every: _soon, ask: (_) => adminOf(context).now(), build: (context, l, now) {
    final lib = LibraryOf.of(context), big = Room.of(context).big, unsure = l.count('unsure');
    Widget end(LibFolder f) => Row(mainAxisSize: MainAxisSize.min, spacing: 14, children: [
      if (big && lib is Limits && lib.people.length > 1) FacesOf([for (final p in lib.people) if (lib.seesFolder(p.id, f)) p].take(6).toList(), 32),
      const Ic('right', size: 20, color: Hue.dim)]);
    return Inside([
      if (l.scan.on) Padding(padding: const EdgeInsets.only(bottom: 18), child: Looking(l)),
      if (unsure > 0) Two(const SizedBox(width: 24, child: Center(child: Dot(Health.wait))), unsure == 1 ? '1 title needs you' : '${thousands(unsure)} titles need you', 'Which movie or show is it?', end: const Ic('right', size: 20, color: Hue.dim), onTap: () async { await Go.to(context, const NeedScreen()); await now.again(); }),
      for (final f in l.folders) Two(Ic(f.there ? f.kind.icon : 'disk', color: Hue.soft), f.name, f.there ? holds(l, f) : 'Not connected. Nothing is lost', end: end(f), onTap: () => Further.to(context, f.name, FolderPane(f.id))),
      if (l.folders.isEmpty) Two(const Ic('folder', color: Hue.soft), 'Add your first folder', 'Movies, shows, music, photos or books on the computer of LectusPlay Home', end: const Ic('right', size: 20, color: Hue.dim), onTap: () => addFolder(context)),
      const SizedBox(height: 8),
      On('languages', 'Language of names and stories', () async {
        final to = await pick(context, 'Language of names and stories', [for (final (_, n) in languages) n], nameIn(languages, l.language));
        if (to != null) await now.does((c) => LibraryAdmin(c.home).set({'language': codeIn(languages, to)}));
      }, value: nameIn(languages, l.language)),
    ]);
  });
}

/// "186 shows, 9,412 episodes": the episodes only where the shows are in one folder.
String holds(LibraryNow l, LibFolder f) {
  if (f.count == 0) return l.scan.on ? 'Not looked through yet' : 'Nothing in it yet';
  final s = many(f.count, f.kind.one), e = l.count('episodes');
  return f.kind == FolderKind.shows && e > 0 && l.folders.where((x) => x.kind == FolderKind.shows || x.kind == FolderKind.mixed).length == 1 ? '$s, ${many(e, 'episode')}' : s;
}

/// "Looking through Movies … 412 of 1,240", with a thin line.
class Looking extends StatelessWidget {
  const Looking(this.now, {super.key});
  final LibraryNow now;
  @override
  Widget build(BuildContext context) {
    final s = now.scan, whole = s.words.startsWith(RegExp(r'\d')), at = now.folders.where((f) => f.id == s.folder).firstOrNull; // "312 of 900 looked up, slow without a key" is a line of its own
    final words = whole ? s.words : at != null ? 'Looking through ${at.name}' : s.words.isEmpty ? 'Looking through your folders' : s.words, far = whole ? '' : s.of > 0 ? '${thousands(s.done)} of ${thousands(s.of)}' : s.done > 0 ? thousands(s.done) : '';
    return MergeSemantics(child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, spacing: 11, children: [
      Row(children: [const SizedBox(width: 24, child: Center(child: Turning())), const SizedBox(width: 16), Expanded(child: Text(words, style: type(15, 600, careWhite, 20))), if (far.isNotEmpty) Padding(padding: const EdgeInsets.only(left: 12), child: Text(far, style: type(15, 500, Hue.soft, 20)))]),
      if (s.of > 0) Bar(s.done / s.of),
    ]));
  }
}

/// The buttons beside the title of the page.
Widget libraryButtons(BuildContext context) {
  void more() => panel<void>(context, 'More', (c) => _More(context));
  return Row(mainAxisSize: MainAxisSize.min, spacing: 10, children: [
    if (Room.of(context).big) MergeSemantics(child: MainButton('Add a folder', () => addFolder(context), icon: 'plus', height: 46, size: 16)) else Round('plus', 'Add a folder', () => addFolder(context), color: Hue.purple, ink: Hue.on),
    Round('more', 'More', more, size: Room.of(context).big ? 46 : 44),
  ]);
}

/// What is seldom needed. [page] is where it was opened, as this panel is gone when something else opens.
class _More extends StatelessWidget {
  const _More(this.page);
  final BuildContext page;
  @override
  Widget build(BuildContext context) => CarePane<LibraryNow>(ask: (_) => adminOf(context).now(), build: (context, l, now) {
    Future<bool> set(Map<String, Object?> s) => now.does((c) => LibraryAdmin(c.home).set(s));
    Widget turn(String icon, String name, String under, String what) => Semantics(toggled: l.on(what), child: Two(Ic(icon, color: Hue.soft), name, under, end: Toggle(l.on(what)), onTap: () => set({what: !l.on(what)})));
    void leave(VoidCallback then) { Navigator.pop(context); if (page.mounted) then(); }
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      turn('globe', 'Look up movies and shows', 'Only the name and the year are sent', 'outside'),
      if (l.on('outside')) On('key', 'Key of TMDB', () => typed(context, 'Key of TMDB', [('Key', '', false)], (v) async {
        try { await adminOf(context).set({'tmdb': v.first}); await now.again(); return null; } catch (e) { return careWhy(e); }
      }, gone: l.on('tmdb') ? 'Use none' : '', words: 'It works without one, only slower. Whoever has an account at themoviedb.org finds a key there, under Settings, API.'), value: l.on('tmdb') ? 'Yours' : 'None'),
      On('user', 'Age limits as in', () async {
        final to = await pick(context, 'Age limits as in', [for (final (_, n) in countries) n], nameIn(countries, l.country));
        if (to != null) await set({'country': codeIn(countries, to)});
      }, value: nameIn(countries, l.country)),
      turn('layers', 'Collections by themselves', 'The movies of one series stand together', 'sets'),
      turn('disk', 'Keep names and pictures beside the movies', 'So other programs can read them', 'nfo'),
      Two(const Ic('download', color: Hue.soft), 'Bring everything from another server', 'Jellyfin or Emby', end: const Ic('right', size: 20, color: Hue.dim), onTap: () => leave(() => Go.to(page, const MovingScreen()))),
      Line('reload', 'Look through everything again', onTap: () => leave(() => doing(page, adminOf(page).scan(all: true), done: 'It looks through everything'))),
    ]);
  });
}

/// One folder: press a face, and it no longer sees what is in it.
class FolderPane extends StatelessWidget {
  const FolderPane(this.id, {super.key});
  final String id;

  @override
  Widget build(BuildContext context) => CarePane<LibraryNow>(every: LibraryPane._soon, ask: (_) => adminOf(context).now(), build: (context, l, now) {
    final f = l.folders.where((f) => f.id == id).firstOrNull;
    if (f == null) return const Inside([Words('This folder is not in LectusPlay any more.')]);
    final lib = LibraryOf.of(context), here = l.scan.on && (l.scan.folder == id || l.scan.folder.isEmpty);
    Future<bool> change(Map<String, Object?> to) => now.does((c) => LibraryAdmin(c.home).change(f, to));
    return Inside([
      if (here) Padding(padding: const EdgeInsets.only(bottom: 14), child: Looking(l)) else if (!f.there) const Padding(padding: EdgeInsets.only(bottom: 14), child: Words('Its disk is not connected. Nothing is lost: everything is back as soon as it is there.')),
      On('pencil', 'Name', () => typed(context, 'Name of this folder', [('Name', f.name, false)], (v) async {
        if (v.first.isEmpty) return 'It needs a name.';
        try { await adminOf(context).change(f, {'name': v.first}); await now.again(); return null; } catch (e) { return careWhy(e); }
      }), value: f.name),
      On(f.kind.icon, 'Kind', () async {
        final to = await pick(context, 'What is in it?', [for (final k in FolderKind.values) k.title], f.kind.title);
        if (to != null && to != f.kind.title) await change({'kind': FolderKind.values.firstWhere((k) => k.title == to).name});
      }, value: f.kind.title),
      if (f.fixed) Line('folder', 'Folder', value: f.path) else On('folder', 'Folder', () async {
        final to = await Navigator.of(context, rootNavigator: true).push(MaterialPageRoute<String>(builder: (_) => PlaceScreen(f.kind, from: f.path)));
        if (to != null && to != f.path) await change({'path': to});
      }, value: f.path),
      Line('clock', 'Looked through', said: 'Looked through: ${_when(l, lib)}. Look for new files now', value: here ? 'Now' : _when(l, lib), end: here ? null : const Ic('reload', size: 20), onTap: here ? null : () => now.does((c) => LibraryAdmin(c.home).scan(folder: id), done: 'Looking for new files')),
      if (lib is Limits && lib.people.length > 1 && lib.librarySid != null) ...[const Over('Who sees it', above: 18), const SizedBox(height: 8), Wrap(spacing: 22, runSpacing: 16, children: [for (final p in lib.people) _face(context, lib, p, f)]), const SizedBox(height: 14)],
      if (!f.fixed) Two(const Ic('trash', color: Hue.soft), 'Take out of LectusPlay', 'Your files stay where they are', onTap: () async {
        if (await askFirst(context, 'Take out “${f.name}”?', 'It disappears from LectusPlay for everybody. Your files stay where they are.', 'Take it out') && context.mounted && await doing(context, adminOf(context).remove(f), done: '“${f.name}” is taken out') && context.mounted) Further.back(context);
      }),
    ]);
  });

  String _when(LibraryNow l, Library lib) => l.scan.last == null ? 'Not yet' : whenWords(l.scan.last!, lib.now);

  Widget _face(BuildContext context, Limits lib, Person p, LibFolder f) {
    final on = lib.seesFolder(p.id, f);
    return Semantics(checked: on, child: Press(label: '${p.name}, ${on ? 'sees it' : 'does not see it'}', radius: 16, onTap: p.admin ? () => say(context, 'An admin sees everything') : () => changeLimit(context, p.id, (_) => lib.withFolder(p.id, f, !on)), child: SizedBox(width: 80, child: Column(children: [
      AnimatedOpacity(opacity: on ? 1 : .35, duration: const Duration(milliseconds: 150), child: Face.of(p, size: 62)), const SizedBox(height: 8),
      Text(p.name, maxLines: 2, textAlign: TextAlign.center, overflow: TextOverflow.ellipsis, style: type(14, 600, on ? careWhite : Hue.dim, 18)),
    ]))));
  }
}

// ---- languages and countries, by the short names Home knows

const languages = [('en', 'English'), ('de', 'Deutsch'), ('fr', 'Français'), ('es', 'Español'), ('it', 'Italiano'), ('nl', 'Nederlands'), ('pt', 'Português'), ('pl', 'Polski'), ('sv', 'Svenska'), ('da', 'Dansk'), ('nb', 'Norsk'), ('fi', 'Suomi'), ('cs', 'Čeština'), ('tr', 'Türkçe'), ('ar', 'العربية'), ('ja', '日本語'), ('ko', '한국어'), ('zh', '中文')];
const countries = [('US', 'United States'), ('GB', 'United Kingdom'), ('CA', 'Canada'), ('AU', 'Australia'), ('DE', 'Germany'), ('FR', 'France'), ('ES', 'Spain'), ('IT', 'Italy'), ('NL', 'Netherlands'), ('BE', 'Belgium'), ('CH', 'Switzerland'), ('AT', 'Austria'), ('PT', 'Portugal'),
  ('BR', 'Brazil'), ('MX', 'Mexico'), ('PL', 'Poland'), ('SE', 'Sweden'), ('DK', 'Denmark'), ('NO', 'Norway'), ('FI', 'Finland'), ('IE', 'Ireland'), ('TR', 'Türkiye'), ('JP', 'Japan')];
String nameIn(List<(String, String)> all, String code) => all.where((x) => x.$1.toLowerCase() == code.toLowerCase()).firstOrNull?.$2 ?? code;
String codeIn(List<(String, String)> all, String name) => all.firstWhere((x) => x.$2 == name).$1;
