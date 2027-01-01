#!/usr/bin/env python3
"""Writes how the web app and Home talk about titles, from what the bridge made for Dart (apps/lectusplay/lib/rust), after each change of the core's wrapper:
   src/types.rs   every answer as text, for Home
   ../../lectusplay/lib/web/far.g.dart   the same calls as in the app, over the line
Usage: make.py         make.py check   says whether both are as they should be"""
import pathlib, re, sys

here = pathlib.Path(__file__).resolve().parent
rust = here.parent.parent / 'lectusplay' / 'lib' / 'rust'
# What goes over the line. Nothing with a login in it.
OUT = '''TitleOut GroupOut EpisodeOut ScreensOut DetailsOut ProgrammeOut AiringOut Counts StepOut Facts FoundOut PlayOut MoreOut BesideOut ChapterOut SessionOut SeenOut CategoryOut AgesOut
CardOut RowOut AppOut FrontOut ChoicesOut PageOut ShelfOut MarkOut ReviewOut ToldOut NewsOut HeroOut SoonOut FirstOut TonightOut EventOut EventPlaceOut PlaceOut AddressOut CodeOut PassOut RoleOut AwardOut EpisodeDeep SeasonDeep MoneyOut NextOut DeepOut WorkOut PersonOut SomeoneOut ExtraOut SetOut TimelineOut MediaPlace MediaPerson MediaPass PlexServerOut OwnListOut SeenThereOut RuleOut OwnOut HiddenOut SaidOut GuideOut'''.split()
IN = 'LoginIn OwnListOut AskOut Wants GuideIn WantedOut SessionOut PlaceIn MediaPlace RuleIn SidIn'.split()
CALLS = '''CoreAdultAmong CoreAirings CoreArrived CoreCategories CoreCounts CoreDetails CoreEpisodes CoreEvents CoreFilmsOn CoreFind CoreGroups CoreGuide CoreHead CoreHiddenAmong CorePlay CorePlayEpisode CorePlayPast
CoreRefresh CoreScreens CoreSetWants CoreSimilar CoreTitle CoreTitles CoreUnknownAges CoreVersions OutsideFirst OutsideMakeFor OutsideMarks OutsideNews OutsideShelves OutsideTold
BrowseBrowse BrowseChoices BrowseFront LiveLiveCategories LiveLiveInside LiveLiveRegions LiveLiveSmaller SourcesForget SourcesMark SourcesSeen SourcesTell HomeHomePlaces
CoreInside CoreSomeone CoreWithPerson CoreSets CorePlayExtra OutsideSeasons OutsideSeason OutsideEpisode OutsideDeep OutsidePerson
CoreCheckAddresses CoreRefreshGuide OutsideTraktCode OutsideTraktTry OutsideTraktRenew OutsideOwnLists OutsideOwnLink OutsideOwnRow OutsideOwnSeen OutsideOwnRate OutsideOwnWatch OutsideCheckMdblist OutsideSimklCode OutsideSimklTry OutsideSimklRenew
DoorLook DoorPeople DoorSignIn DoorQuickThere DoorQuickStart DoorQuickWait DoorFind DoorPlexStart DoorPlexWait DoorPlexServers
ChannelsLiveRules ChannelsLiveShown ChannelsLiveOwn ChannelsLiveOwnChannels ChannelsLiveHidden ChannelsLiveHide ChannelsLiveHideCategory ChannelsLivePutGroup ChannelsLiveRemoveGroup ChannelsLiveOrderGroups
ChannelsLivePlace ChannelsLiveSaid ChannelsLiveSay ChannelsLiveGain ChannelsLiveAllSaid ChannelsLiveGuides ChannelsLiveGuidesMore ChannelsLiveGuideSays ChannelsSayNewestFirst'''.split()
# Addresses of pictures: Home fetches them, so the browser gets another address (watch/seal.rs).
PICTURES = {'picture', 'wide', 'poster', 'still', 'logo', 'stills', 'wides', 'sheets'}

text = '\n'.join((rust / 'api' / f).read_text() for f in sorted(p.name for p in (rust / 'api').glob('*.dart')))
classes = {}
for m in re.finditer(r'^class (\w+)[^{]*\{(.*?)^\}', text, re.S | re.M):
    classes[m[1]] = [(t, n) for t, n in re.findall(r'^  final (.+?) (\w+);', m[2], re.M)]
snake = lambda n: re.sub(r'([A-Z])', lambda m: '_' + m[1].lower(), n.rstrip('_'))

def read(t, x):
    if t.endswith('?'): return f'{x} == null ? null : {read(t[:-1], x)}'
    if t in ('int', 'bool', 'String'): return f'{x} as {t}'
    if t == 'double': return f'({x} as num).toDouble()'
    if t == 'PlatformInt64': return f'PlatformInt64Util.from(({x} as num).toInt())'
    if m := re.fullmatch(r'List<\((\w+), ?(\w+)\)>', t): return f'[for (final x in {x} as List) ((x as List)[0] as {m[1]}, x[1] as {m[2]})]'
    if m := re.fullmatch(r'List<(.+)>', t): return f'[for (final x in {x} as List) {read(m[1], "x")}]'
    return f'_{t}({x} as List)'
def write(t, x):
    if t.endswith('?'): return x if write(t[:-1], x) == x else f'{x} == null ? null : {write(t[:-1], x + "!")}'
    if t in ('int', 'bool', 'String', 'double', 'List<String>'): return x
    if t == 'PlatformInt64': return f'{x}.toInt()'
    if m := re.fullmatch(r'List<(.+)>', t): return f'[for (final x in {x}) {write(m[1], "x")}]'
    if t in ('Core', 'Outside', 'Door'): return None
    return f'_of{t}({x})'

d = ['// Written by apps/home/lists/make.py: change that, not this.', '// ignore_for_file: invalid_use_of_internal_member, implementation_imports, non_constant_identifier_names',
     "import 'dart:async';", '', "import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';", '',
     *(f"import '../rust/api/{f}.dart';" for f in 'browse channels depth discover home library limits live sources wants'.split() if f != 'live'), "import '../rust/frb_generated.dart';", '',
     '/// The calls of the core that Home answers for the web app. What is missing here is in far.dart.', 'abstract class FarCalls implements RustLibApi {',
     '  Future<dynamic> ask(String what, List<Object?> args);', '  Stream<dynamic> hear(String what, List<Object?> args);']
api = re.search(r'^abstract class RustLibApi .*?^\}', (rust / 'frb_generated.dart').read_text(), re.S | re.M)[0]
sigs = {m[2]: (m[1], m[3]) for m in re.finditer(r'^  ((?:Future|Stream)<[^;(]+?>) crateApi(\w+)\(\{([^;]*?)\}\);', api, re.S | re.M)}
for c in CALLS:
    name = next(n for n in sigs if n.endswith(c) and re.fullmatch(r'(Library|Discover|Browse|Live|Sources|Home|Depth)' + c if not n == c else c, n))
    kind, args = sigs[name]
    args = [a.strip() for a in re.split(r',(?![^<(]*[>)])', args) if a.strip()]
    ps = [(a.split()[-2] if not a.startswith('required') else ' '.join(a.split()[1:-1]), a.split()[-1]) for a in args]
    sent = [w for t, n in ps if n != 'that' and (w := write(t, n)) is not None]
    what, stream, inner = re.sub(r'(?<!^)([A-Z])', lambda m: '_' + m[1].lower(), re.sub(r'^(Core|Outside|Browse|LiveLive|Live|Sources|HomeHome)', '', c)).lower(), kind.startswith('Stream'), re.fullmatch(r'\w+<(.+)>', kind, re.S)[1]
    if c.startswith('Browse'): what = 'page' if c.endswith('Browse') else what
    if c.startswith('LiveLive'): what = 'live_' + what
    if c.startswith('Sources'): what = 'media_' + what
    a = f"'{what}', [{', '.join(sent)}]"
    head = f"  @override\n  {kind} crateApi{name}({{{', '.join(args)}}}) "
    me = 'this.' if re.search(r'\bask\b(?=[,})])', head) else ''
    d.append(head + (f'=> hear({a}).map((x) => {read(inner, "x")});' if stream else f'async => await {me}ask({a});' if inner == 'void' else f'async {{ final x = await {me}ask({a}); return {read(inner, "x")}; }}'))
d += ['}', '']
# What the app holds in its hands: the same objects, which only ask the calls above.
impl = (rust / 'frb_generated.dart').read_text()
for c in 'Core Outside Door'.split():
    b = re.search(r'^class %sImpl extends RustOpaque implements %s \{(.*?)^\}' % (c, c), impl, re.S | re.M)[1]
    b = b[b.index('  );\n') + 5:]
    d.append(f'class Far{c} implements {c} {{\n  @override\n  void dispose() {{}}\n  @override\n  bool get isDisposed => false;\n' + re.sub(r'^  (?=(?:Future|Stream|void|bool|HomeState|String|List)\b)', '  @override\n  ', re.sub(r'^\s*///.*\n', '', b, flags=re.M), flags=re.M).replace('\n\n', '\n').rstrip() + '\n}')
d.append('')
for c in OUT:
    f = classes[c]
    d.append(f"{c} _{c}(List a) => {c}({', '.join(n + ': ' + read(t, 'a[%d]' % i) for i, (t, n) in enumerate(f))});")
for c in IN:
    d.append(f"List _of{c}({c} x) => [{', '.join(write(t, 'x.' + n) for t, n in classes[c])}];")
dart = '\n'.join(d) + '\n'

r = ['//! Written by make.py: change that, not this.', 'use crate::answer::{From, Json, Pictured, Put, Way};']
where = {}
for f in 'browse channels depth discover home library live sources wants limits'.split():
    for m in re.finditer(r'^class (\w+)', (rust / 'api' / f'{f}.dart').read_text(), re.M): where[m[1]] = f
use = {}
for c in sorted({*OUT, *IN}): use.setdefault('crate::places' if where[c] == 'home' else f'crate::api::{where[c]}', []).append(c)
r += [f"use {m}::{{{', '.join(l)}}};" if len(l) > 1 else f'use {m}::{l[0]};' for m, l in sorted(use.items())]
r.append('\nmacro_rules! put {\n    ($($t:ident { $($f:ident $($pic:literal)?),* })*) => { $(impl Put for $t {\n        fn put(&self, to: &mut String, way: &Way) {\n            to.push(\'[\');\n            $(one!(self.$f, to, way $(, $pic)?);\n            to.push(\',\');)*\n            to.pop();\n            to.push(\']\');\n        }\n    })* };\n}')
r.append('macro_rules! one {\n    ($x:expr, $to:ident, $way:ident) => { $x.put($to, $way) };\n    ($x:expr, $to:ident, $way:ident, $pic:literal) => { $x.seen($way).put($to, $way) };\n}')
r.append('macro_rules! from {\n    ($($t:ident { $($f:ident),* })*) => { $(impl From for $t {\n        fn from(j: &Json) -> Option<$t> {\n            let Json::List(l) = j else { return None };\n            let mut l = l.iter();\n            Some($t { $($f: From::from(l.next()?)?),* })\n        }\n    })* };\n}')
marked = lambda n: snake(n) + (' "p"' if n in PICTURES else '')
r.append('put! {\n' + '\n'.join(f"    {c} {{ {', '.join(marked(n) for _, n in classes[c])} }}" for c in OUT) + '\n}')
r.append('from! {\n' + '\n'.join(f"    {c} {{ {', '.join(snake(n) for _, n in classes[c])} }}" for c in IN) + '\n}')
rs = '\n'.join(r) + '\n'
files = {here / 'src' / 'types.rs': rs, here.parent.parent / 'lectusplay' / 'lib' / 'web' / 'far.g.dart': dart}
if sys.argv[1:] == ['check']:
    old = [str(p) for p, t in files.items() if not p.exists() or p.read_text() != t]
    sys.exit(f"Not as apps/home/lists/make.py writes them: {', '.join(old)}" if old else 0)
for p, t in files.items(): p.parent.mkdir(parents=True, exist_ok=True); p.write_text(t)
