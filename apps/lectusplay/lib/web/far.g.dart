// Written by apps/home/lists/make.py: change that, not this.
// ignore_for_file: invalid_use_of_internal_member, implementation_imports, non_constant_identifier_names
import 'dart:async';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';

import '../rust/api/browse.dart';
import '../rust/api/channels.dart';
import '../rust/api/depth.dart';
import '../rust/api/discover.dart';
import '../rust/api/home.dart';
import '../rust/api/library.dart';
import '../rust/api/limits.dart';
import '../rust/api/sources.dart';
import '../rust/api/wants.dart';
import '../rust/frb_generated.dart';

/// The calls of the core that Home answers for the web app. What is missing here is in far.dart.
abstract class FarCalls implements RustLibApi {
  Future<dynamic> ask(String what, List<Object?> args);
  Stream<dynamic> hear(String what, List<Object?> args);
  @override
  Future<List<String>> crateApiLibraryCoreAdultAmong({required Core that, required List<String> keys}) async { final x = await ask('adult_among', [keys]); return [for (final x in x as List) x as String]; }
  @override
  Future<List<AiringOut>> crateApiLibraryCoreAirings({required Core that, required String text, required int most}) async { final x = await ask('airings', [text, most]); return [for (final x in x as List) _AiringOut(x as List)]; }
  @override
  Future<List<TitleOut?>> crateApiLibraryCoreArrived({required Core that, required List<WantedOut> wanted}) async { final x = await ask('arrived', [[for (final x in wanted) _ofWantedOut(x)]]); return [for (final x in x as List) x == null ? null : _TitleOut(x as List)]; }
  @override
  Future<List<CategoryOut>> crateApiLibraryCoreCategories({required Core that, required int service}) async { final x = await ask('categories', [service]); return [for (final x in x as List) _CategoryOut(x as List)]; }
  @override
  Future<Counts> crateApiLibraryCoreCounts({required Core that, required int service}) async { final x = await ask('counts', [service]); return _Counts(x as List); }
  @override
  Future<DetailsOut> crateApiLibraryCoreDetails({required Core that, required String key}) async { final x = await ask('details', [key]); return _DetailsOut(x as List); }
  @override
  Future<List<EpisodeOut>> crateApiLibraryCoreEpisodes({required Core that, required String key}) async { final x = await ask('episodes', [key]); return [for (final x in x as List) _EpisodeOut(x as List)]; }
  @override
  Future<List<EventOut>> crateApiLibraryCoreEvents({required Core that, required PlatformInt64 from, required PlatformInt64 to}) async { final x = await ask('events', [from.toInt(), to.toInt()]); return [for (final x in x as List) _EventOut(x as List)]; }
  @override
  Future<List<TonightOut>> crateApiLibraryCoreFilmsOn({required Core that, required PlatformInt64 from, required PlatformInt64 to, required int most}) async { final x = await ask('films_on', [from.toInt(), to.toInt(), most]); return [for (final x in x as List) _TonightOut(x as List)]; }
  @override
  Future<FoundOut> crateApiLibraryCoreFind({required Core that, required String text, required bool live, required bool movies, required bool shows, required int most}) async { final x = await ask('find', [text, live, movies, shows, most]); return _FoundOut(x as List); }
  @override
  Future<List<GroupOut>> crateApiLibraryCoreGroups({required Core that, required int of}) async { final x = await ask('groups', [of]); return [for (final x in x as List) _GroupOut(x as List)]; }
  @override
  Future<List<ProgrammeOut>> crateApiLibraryCoreGuide({required Core that, required String key}) async { final x = await ask('guide', [key]); return [for (final x in x as List) _ProgrammeOut(x as List)]; }
  @override
  Future<TitleOut?> crateApiLibraryCoreHead({required Core that, required String key}) async { final x = await ask('head', [key]); return x == null ? null : _TitleOut(x as List); }
  @override
  Future<List<String>> crateApiLibraryCoreHiddenAmong({required Core that, required List<String> keys}) async { final x = await ask('hidden_among', [keys]); return [for (final x in x as List) x as String]; }
  @override
  Future<PlayOut> crateApiLibraryCorePlay({required Core that, required String key}) async { final x = await ask('play', [key]); return _PlayOut(x as List); }
  @override
  Future<PlayOut> crateApiLibraryCorePlayEpisode({required Core that, required String key, required String episode}) async { final x = await ask('play_episode', [key, episode]); return _PlayOut(x as List); }
  @override
  Future<PlayOut> crateApiLibraryCorePlayPast({required Core that, required String key, required PlatformInt64 start, required PlatformInt64 stop, required bool other}) async { final x = await ask('play_past', [key, start.toInt(), stop.toInt(), other]); return _PlayOut(x as List); }
  @override
  Stream<StepOut> crateApiLibraryCoreRefresh({required Core that, required int service}) => hear('refresh', [service]).map((x) => _StepOut(x as List));
  @override
  Future<ScreensOut> crateApiLibraryCoreScreens({required Core that, required String key}) async { final x = await ask('screens', [key]); return _ScreensOut(x as List); }
  @override
  Future<void> crateApiLibraryCoreSetWants({required Core that, required Wants wants}) async => await ask('set_wants', [_ofWants(wants)]);
  @override
  Future<List<TitleOut>> crateApiLibraryCoreSimilar({required Core that, required String key, required int most}) async { final x = await ask('similar', [key, most]); return [for (final x in x as List) _TitleOut(x as List)]; }
  @override
  Future<TitleOut?> crateApiLibraryCoreTitle({required Core that, required String key}) async { final x = await ask('title', [key]); return x == null ? null : _TitleOut(x as List); }
  @override
  Future<List<TitleOut>> crateApiLibraryCoreTitles({required Core that, required int of, required String group, required int order, required int from, required int most}) async { final x = await ask('titles', [of, group, order, from, most]); return [for (final x in x as List) _TitleOut(x as List)]; }
  @override
  Future<AgesOut> crateApiLibraryCoreUnknownAges({required Core that}) async { final x = await ask('unknown_ages', []); return _AgesOut(x as List); }
  @override
  Future<List<TitleOut>> crateApiLibraryCoreVersions({required Core that, required String key, required String language}) async { final x = await ask('versions', [key, language]); return [for (final x in x as List) _TitleOut(x as List)]; }
  @override
  Future<FirstOut> crateApiDiscoverOutsideFirst({required Outside that, required Core core}) async { final x = await ask('first', []); return _FirstOut(x as List); }
  @override
  Future<void> crateApiDiscoverOutsideMakeFor({required Outside that, required Core core, required String who, required List<String> seen, required bool outside}) async => await ask('make_for', [who, seen, outside]);
  @override
  Future<List<MarkOut>> crateApiDiscoverOutsideMarks({required Outside that, required int kindOf, required String name, required int year}) async { final x = await ask('marks', [kindOf, name, year]); return [for (final x in x as List) _MarkOut(x as List)]; }
  @override
  Future<List<NewsOut>> crateApiDiscoverOutsideNews({required Outside that, required Core core, required List<String> keys, required bool ask}) async { final x = await this.ask('news', [keys, ask]); return [for (final x in x as List) _NewsOut(x as List)]; }
  @override
  Future<List<ShelfOut>> crateApiDiscoverOutsideShelves({required Outside that, required Core core, required String who}) async { final x = await ask('shelves', [who]); return [for (final x in x as List) _ShelfOut(x as List)]; }
  @override
  Future<ToldOut> crateApiDiscoverOutsideTold({required Outside that, required int kindOf, required String name, required int year}) async { final x = await ask('told', [kindOf, name, year]); return _ToldOut(x as List); }
  @override
  Future<PageOut> crateApiBrowseBrowse({required Core core, required int of, required AskOut ask, required int from, required int most}) async { final x = await this.ask('page', [of, _ofAskOut(ask), from, most]); return _PageOut(x as List); }
  @override
  Future<ChoicesOut> crateApiBrowseChoices({required Core core, required int of}) async { final x = await ask('choices', [of]); return _ChoicesOut(x as List); }
  @override
  Future<FrontOut> crateApiBrowseFront({required Core core, required int of, required List<String> seen}) async { final x = await ask('front', [of, seen]); return _FrontOut(x as List); }
  @override
  Future<List<GroupOut>> crateApiLiveLiveCategories({required Core core}) async { final x = await ask('live_categories', []); return [for (final x in x as List) _GroupOut(x as List)]; }
  @override
  Future<List<TitleOut>> crateApiLiveLiveInside({required Core core, required String group, required String name, required bool byName}) async { final x = await ask('live_inside', [group, name, byName]); return [for (final x in x as List) _TitleOut(x as List)]; }
  @override
  Future<List<GroupOut>> crateApiLiveLiveRegions({required Core core, required List<String> own}) async { final x = await ask('live_regions', [own]); return [for (final x in x as List) _GroupOut(x as List)]; }
  @override
  Future<List<GroupOut>> crateApiLiveLiveSmaller({required Core core, required String group}) async { final x = await ask('live_smaller', [group]); return [for (final x in x as List) _GroupOut(x as List)]; }
  @override
  Future<void> crateApiSourcesForget({required Core core, required String key, required String episode}) async => await ask('media_forget', [key, episode]);
  @override
  Future<void> crateApiSourcesMark({required Core core, required String key, required String episode, required bool done}) async => await ask('media_mark', [key, episode, done]);
  @override
  Future<List<SeenOut>> crateApiSourcesSeen({required Core core, required int service, required bool all}) async { final x = await ask('media_seen', [service, all]); return [for (final x in x as List) _SeenOut(x as List)]; }
  @override
  Future<void> crateApiSourcesTell({required Core core, required SessionOut session, required int what, required PlatformInt64 at, required bool paused}) async => await ask('media_tell', [_ofSessionOut(session), what, at.toInt(), paused]);
  @override
  Future<List<PlaceOut?>> crateApiHomeHomePlaces({required Core core, required List<PlaceIn> all}) async { final x = await ask('places', [[for (final x in all) _ofPlaceIn(x)]]); return [for (final x in x as List) x == null ? null : _PlaceOut(x as List)]; }
  @override
  Future<DetailsOut> crateApiLibraryCoreInside({required Core that, required String key, required String episode}) async { final x = await ask('inside', [key, episode]); return _DetailsOut(x as List); }
  @override
  Future<SomeoneOut> crateApiLibraryCoreSomeone({required Core that, required String key, required String id}) async { final x = await ask('someone', [key, id]); return _SomeoneOut(x as List); }
  @override
  Future<List<TitleOut>> crateApiLibraryCoreWithPerson({required Core that, required String name, required int most}) async { final x = await ask('with_person', [name, most]); return [for (final x in x as List) _TitleOut(x as List)]; }
  @override
  Future<List<SetOut>> crateApiLibraryCoreSets({required Core that, required String key}) async { final x = await ask('sets', [key]); return [for (final x in x as List) _SetOut(x as List)]; }
  @override
  Future<PlayOut> crateApiLibraryCorePlayExtra({required Core that, required String key, required String id}) async { final x = await ask('play_extra', [key, id]); return _PlayOut(x as List); }
  @override
  Future<List<SeasonDeep>> crateApiDiscoverOutsideSeasons({required Outside that, required String name, required int year}) async { final x = await ask('seasons', [name, year]); return [for (final x in x as List) _SeasonDeep(x as List)]; }
  @override
  Future<SeasonDeep> crateApiDiscoverOutsideSeason({required Outside that, required String name, required int year, required int number}) async { final x = await ask('season', [name, year, number]); return _SeasonDeep(x as List); }
  @override
  Future<EpisodeDeep?> crateApiDiscoverOutsideEpisode({required Outside that, required String name, required int year, required int season, required int number}) async { final x = await ask('episode', [name, year, season, number]); return x == null ? null : _EpisodeDeep(x as List); }
  @override
  Future<DeepOut> crateApiDiscoverOutsideDeep({required Outside that, required int kindOf, required String name, required int year}) async { final x = await ask('deep', [kindOf, name, year]); return _DeepOut(x as List); }
  @override
  Future<PersonOut?> crateApiDiscoverOutsidePerson({required Outside that, required Core core, required String name, required int kindOf, required String work, required int year}) async { final x = await ask('person', [name, kindOf, work, year]); return x == null ? null : _PersonOut(x as List); }
  @override
  Future<List<AddressOut>> crateApiLibraryCoreCheckAddresses({required Core that, required int service}) async { final x = await ask('check_addresses', [service]); return [for (final x in x as List) _AddressOut(x as List)]; }
  @override
  Future<int> crateApiLibraryCoreRefreshGuide({required Core that, required int service}) async { final x = await ask('refresh_guide', [service]); return x as int; }
  @override
  Future<CodeOut> crateApiDiscoverOutsideTraktCode({required Outside that, required String id}) async { final x = await ask('trakt_code', [id]); return _CodeOut(x as List); }
  @override
  Future<PassOut?> crateApiDiscoverOutsideTraktTry({required Outside that, required String id, required String secret, required String device}) async { final x = await ask('trakt_try', [id, secret, device]); return x == null ? null : _PassOut(x as List); }
  @override
  Future<PassOut> crateApiDiscoverOutsideTraktRenew({required Outside that, required String id, required String secret, required String refresh}) async { final x = await ask('trakt_renew', [id, secret, refresh]); return _PassOut(x as List); }
  @override
  Future<List<OwnListOut>> crateApiDiscoverOutsideOwnLists({required Outside that, required LoginIn login}) async { final x = await ask('own_lists', [_ofLoginIn(login)]); return [for (final x in x as List) _OwnListOut(x as List)]; }
  @override
  Future<OwnListOut> crateApiDiscoverOutsideOwnLink({required Outside that, required List<LoginIn> logins, required String link}) async { final x = await ask('own_link', [[for (final x in logins) _ofLoginIn(x)], link]); return _OwnListOut(x as List); }
  @override
  Future<ShelfOut> crateApiDiscoverOutsideOwnRow({required Outside that, required Core core, required String who, required List<LoginIn> logins, required OwnListOut list, required bool fetch}) async { final x = await ask('own_row', [who, [for (final x in logins) _ofLoginIn(x)], _ofOwnListOut(list), fetch]); return _ShelfOut(x as List); }
  @override
  Future<List<SeenThereOut>> crateApiDiscoverOutsideOwnSeen({required Outside that, required Core core, required LoginIn login}) async { final x = await ask('own_seen', [_ofLoginIn(login)]); return [for (final x in x as List) _SeenThereOut(x as List)]; }
  @override
  Future<bool> crateApiDiscoverOutsideOwnRate({required Outside that, required LoginIn login, required int kindOf, required String name, required int year, required int mark}) async { final x = await ask('own_rate', [_ofLoginIn(login), kindOf, name, year, mark]); return x as bool; }
  @override
  Future<bool> crateApiDiscoverOutsideOwnWatch({required Outside that, required LoginIn login, required String what, required String name, required int year, required int season, required int number, required double percent}) async { final x = await ask('own_watch', [_ofLoginIn(login), what, name, year, season, number, percent]); return x as bool; }
  @override
  Future<String?> crateApiDiscoverOutsideCheckMdblist({required Outside that, required String key}) async { final x = await ask('check_mdblist', [key]); return x == null ? null : x as String; }
  @override
  Future<CodeOut> crateApiDiscoverOutsideSimklCode({required Outside that, required String id}) async { final x = await ask('simkl_code', [id]); return _CodeOut(x as List); }
  @override
  Future<PassOut?> crateApiDiscoverOutsideSimklTry({required Outside that, required String id, required String device}) async { final x = await ask('simkl_try', [id, device]); return x == null ? null : _PassOut(x as List); }
  @override
  Future<PassOut> crateApiDiscoverOutsideSimklRenew({required Outside that, required String id, required String refresh}) async { final x = await ask('simkl_renew', [id, refresh]); return _PassOut(x as List); }
  @override
  Future<MediaPlace> crateApiSourcesDoorLook({required Door that, required String address}) async { final x = await ask('door_look', [address]); return _MediaPlace(x as List); }
  @override
  Future<List<MediaPerson>> crateApiSourcesDoorPeople({required Door that, required MediaPlace place}) async { final x = await ask('door_people', [_ofMediaPlace(place)]); return [for (final x in x as List) _MediaPerson(x as List)]; }
  @override
  Future<MediaPass> crateApiSourcesDoorSignIn({required Door that, required MediaPlace place, required String name, required String password}) async { final x = await ask('door_sign_in', [_ofMediaPlace(place), name, password]); return _MediaPass(x as List); }
  @override
  Future<bool> crateApiSourcesDoorQuickThere({required Door that, required MediaPlace place}) async { final x = await ask('door_quick_there', [_ofMediaPlace(place)]); return x as bool; }
  @override
  Future<String> crateApiSourcesDoorQuickStart({required Door that, required MediaPlace place}) async { final x = await ask('door_quick_start', [_ofMediaPlace(place)]); return x as String; }
  @override
  Future<MediaPass?> crateApiSourcesDoorQuickWait({required Door that, required MediaPlace place}) async { final x = await ask('door_quick_wait', [_ofMediaPlace(place)]); return x == null ? null : _MediaPass(x as List); }
  @override
  Stream<MediaPlace> crateApiSourcesDoorFind({required Door that, required List<String> own, required int shout, required int port}) => hear('door_find', [own, shout, port]).map((x) => _MediaPlace(x as List));
  @override
  Future<String> crateApiSourcesDoorPlexStart({required Door that}) async { final x = await ask('door_plex_start', []); return x as String; }
  @override
  Future<List<MediaPerson>?> crateApiSourcesDoorPlexWait({required Door that}) async { final x = await ask('door_plex_wait', []); return x == null ? null : [for (final x in x as List) _MediaPerson(x as List)]; }
  @override
  Future<List<PlexServerOut>> crateApiSourcesDoorPlexServers({required Door that, int? person, required String pin}) async { final x = await ask('door_plex_servers', [person, pin]); return [for (final x in x as List) _PlexServerOut(x as List)]; }
  @override
  Future<bool> crateApiChannelsLiveRules({required Core core, required String who, required bool byName, required List<SidIn> sids, required List<RuleIn> records}) async { final x = await ask('channels_live_rules', [who, byName, [for (final x in sids) _ofSidIn(x)], [for (final x in records) _ofRuleIn(x)]]); return x as bool; }
  @override
  Future<List<TitleOut>> crateApiChannelsLiveShown({required Core core, required List<String> keys}) async { final x = await ask('channels_live_shown', [keys]); return [for (final x in x as List) _TitleOut(x as List)]; }
  @override
  Future<List<OwnOut>> crateApiChannelsLiveOwn({required Core core}) async { final x = await ask('channels_live_own', []); return [for (final x in x as List) _OwnOut(x as List)]; }
  @override
  Future<List<TitleOut>> crateApiChannelsLiveOwnChannels({required Core core, required String id}) async { final x = await ask('channels_live_own_channels', [id]); return [for (final x in x as List) _TitleOut(x as List)]; }
  @override
  Future<HiddenOut> crateApiChannelsLiveHidden({required Core core}) async { final x = await ask('channels_live_hidden', []); return _HiddenOut(x as List); }
  @override
  Future<List<RuleOut>> crateApiChannelsLiveHide({required Core core, required List<String> keys, required bool yes}) async { final x = await ask('channels_live_hide', [keys, yes]); return [for (final x in x as List) _RuleOut(x as List)]; }
  @override
  Future<List<RuleOut>> crateApiChannelsLiveHideCategory({required Core core, required String code, required bool yes}) async { final x = await ask('channels_live_hide_category', [code, yes]); return [for (final x in x as List) _RuleOut(x as List)]; }
  @override
  Future<List<RuleOut>> crateApiChannelsLivePutGroup({required Core core, required String id, required String name, required List<String> keys}) async { final x = await ask('channels_live_put_group', [id, name, keys]); return [for (final x in x as List) _RuleOut(x as List)]; }
  @override
  Future<List<RuleOut>> crateApiChannelsLiveRemoveGroup({required Core core, required String id}) async { final x = await ask('channels_live_remove_group', [id]); return [for (final x in x as List) _RuleOut(x as List)]; }
  @override
  Future<List<RuleOut>> crateApiChannelsLiveOrderGroups({required Core core, required List<String> ids}) async { final x = await ask('channels_live_order_groups', [ids]); return [for (final x in x as List) _RuleOut(x as List)]; }
  @override
  Future<List<RuleOut>> crateApiChannelsLivePlace({required Core core, required String key, required String beside, required bool after}) async { final x = await ask('channels_live_place', [key, beside, after]); return [for (final x in x as List) _RuleOut(x as List)]; }
  @override
  Future<SaidOut?> crateApiChannelsLiveSaid({required Core core, required String key}) async { final x = await ask('channels_live_said', [key]); return x == null ? null : _SaidOut(x as List); }
  @override
  Future<List<RuleOut>> crateApiChannelsLiveSay({required Core core, required String key, String? name, String? guide, int? shift, int? gain, int? past}) async { final x = await ask('channels_live_say', [key, name, guide, shift, gain, past]); return [for (final x in x as List) _RuleOut(x as List)]; }
  @override
  Future<int> crateApiChannelsLiveGain({required Core core, required String key}) async { final x = await ask('channels_live_gain', [key]); return x as int; }
  @override
  Future<List<SaidOut>> crateApiChannelsLiveAllSaid({required Core core}) async { final x = await ask('channels_live_all_said', []); return [for (final x in x as List) _SaidOut(x as List)]; }
  @override
  Future<List<GuideOut>> crateApiChannelsLiveGuides({required Core core, required String key, required String text, required bool far}) async { final x = await ask('channels_live_guides', [key, text, far]); return [for (final x in x as List) _GuideOut(x as List)]; }
  @override
  Future<void> crateApiChannelsLiveGuidesMore({required Core core, required String key, required List<String> ids}) async => await ask('channels_live_guides_more', [key, ids]);
  @override
  Future<List<ProgrammeOut>> crateApiChannelsLiveGuideSays({required Core core, required String key, required String id}) async { final x = await ask('channels_live_guide_says', [key, id]); return [for (final x in x as List) _ProgrammeOut(x as List)]; }
  @override
  Future<List<RuleOut>> crateApiChannelsSayNewestFirst({required Core core, required String show_, required String name, required int year, required bool yes}) async { final x = await ask('channels_say_newest_first', [show_, name, year, yes]); return [for (final x in x as List) _RuleOut(x as List)]; }
}

class FarCore implements Core {
  @override
  void dispose() {}
  @override
  bool get isDisposed => false;
  @override
  Future<List<String>> adultAmong({required List<String> keys}) => RustLib
      .instance
      .api
      .crateApiLibraryCoreAdultAmong(that: this, keys: keys);
  @override
  Future<List<AiringOut>> airings({required String text, required int most}) =>
      RustLib.instance.api.crateApiLibraryCoreAirings(
        that: this,
        text: text,
        most: most,
      );
  @override
  Future<List<TitleOut?>> arrived({required List<WantedOut> wanted}) => RustLib
      .instance
      .api
      .crateApiLibraryCoreArrived(that: this, wanted: wanted);
  @override
  Future<List<CategoryOut>> categories({required int service}) => RustLib
      .instance
      .api
      .crateApiLibraryCoreCategories(that: this, service: service);
  @override
  Future<List<AddressOut>> checkAddresses({required int service}) => RustLib
      .instance
      .api
      .crateApiLibraryCoreCheckAddresses(that: this, service: service);
  @override
  Future<Counts> counts({required int service}) => RustLib.instance.api
      .crateApiLibraryCoreCounts(that: this, service: service);
  @override
  Future<DetailsOut> details({required String key}) =>
      RustLib.instance.api.crateApiLibraryCoreDetails(that: this, key: key);
  @override
  Future<List<EpisodeOut>> episodes({required String key}) =>
      RustLib.instance.api.crateApiLibraryCoreEpisodes(that: this, key: key);
  @override
  Future<List<EventOut>> events({
    required PlatformInt64 from,
    required PlatformInt64 to,
  }) => RustLib.instance.api.crateApiLibraryCoreEvents(
    that: this,
    from: from,
    to: to,
  );
  @override
  Future<List<TonightOut>> filmsOn({
    required PlatformInt64 from,
    required PlatformInt64 to,
    required int most,
  }) => RustLib.instance.api.crateApiLibraryCoreFilmsOn(
    that: this,
    from: from,
    to: to,
    most: most,
  );
  @override
  Future<FoundOut> find({
    required String text,
    required bool live,
    required bool movies,
    required bool shows,
    required int most,
  }) => RustLib.instance.api.crateApiLibraryCoreFind(
    that: this,
    text: text,
    live: live,
    movies: movies,
    shows: shows,
    most: most,
  );
  @override
  Future<List<GroupOut>> groups({required int of}) =>
      RustLib.instance.api.crateApiLibraryCoreGroups(that: this, of: of);
  @override
  Future<List<ProgrammeOut>> guide({required String key}) =>
      RustLib.instance.api.crateApiLibraryCoreGuide(that: this, key: key);
  @override
  Future<TitleOut?> head({required String key}) =>
      RustLib.instance.api.crateApiLibraryCoreHead(that: this, key: key);
  @override
  Future<List<String>> hiddenAmong({required List<String> keys}) => RustLib
      .instance
      .api
      .crateApiLibraryCoreHiddenAmong(that: this, keys: keys);
  @override
  Future<DetailsOut> inside({required String key, required String episode}) =>
      RustLib.instance.api.crateApiLibraryCoreInside(
        that: this,
        key: key,
        episode: episode,
      );
  @override
  Future<PlayOut> play({required String key}) =>
      RustLib.instance.api.crateApiLibraryCorePlay(that: this, key: key);
  @override
  Future<PlayOut> playEpisode({required String key, required String episode}) =>
      RustLib.instance.api.crateApiLibraryCorePlayEpisode(
        that: this,
        key: key,
        episode: episode,
      );
  @override
  Future<PlayOut> playExtra({required String key, required String id}) =>
      RustLib.instance.api.crateApiLibraryCorePlayExtra(
        that: this,
        key: key,
        id: id,
      );
  @override
  Future<PlayOut> playPast({
    required String key,
    required PlatformInt64 start,
    required PlatformInt64 stop,
    required bool other,
  }) => RustLib.instance.api.crateApiLibraryCorePlayPast(
    that: this,
    key: key,
    start: start,
    stop: stop,
    other: other,
  );
  @override
  void ready({required int service}) => RustLib.instance.api
      .crateApiLibraryCoreReady(that: this, service: service);
  @override
  Stream<StepOut> refresh({required int service}) => RustLib.instance.api
      .crateApiLibraryCoreRefresh(that: this, service: service);
  @override
  Future<int> refreshGuide({required int service}) => RustLib.instance.api
      .crateApiLibraryCoreRefreshGuide(that: this, service: service);
  @override
  Future<ScreensOut> screens({required String key}) =>
      RustLib.instance.api.crateApiLibraryCoreScreens(that: this, key: key);
  @override
  Future<void> setLimits({LimitsIn? limits, required String who}) => RustLib
      .instance
      .api
      .crateApiLibraryCoreSetLimits(that: this, limits: limits, who: who);
  @override
  Future<void> setServices({required List<ServiceIn> all}) =>
      RustLib.instance.api.crateApiLibraryCoreSetServices(that: this, all: all);
  @override
  Future<void> setWants({required Wants wants}) => RustLib.instance.api
      .crateApiLibraryCoreSetWants(that: this, wants: wants);
  @override
  Future<List<SetOut>> sets({required String key}) =>
      RustLib.instance.api.crateApiLibraryCoreSets(that: this, key: key);
  @override
  Future<List<TitleOut>> similar({required String key, required int most}) =>
      RustLib.instance.api.crateApiLibraryCoreSimilar(
        that: this,
        key: key,
        most: most,
      );
  @override
  Future<SomeoneOut> someone({required String key, required String id}) =>
      RustLib.instance.api.crateApiLibraryCoreSomeone(
        that: this,
        key: key,
        id: id,
      );
  @override
  void stop({required int service}) => RustLib.instance.api
      .crateApiLibraryCoreStop(that: this, service: service);
  @override
  Future<TitleOut?> title({required String key}) =>
      RustLib.instance.api.crateApiLibraryCoreTitle(that: this, key: key);
  @override
  Future<List<TitleOut>> titles({
    required int of,
    required String group,
    required int order,
    required int from,
    required int most,
  }) => RustLib.instance.api.crateApiLibraryCoreTitles(
    that: this,
    of: of,
    group: group,
    order: order,
    from: from,
    most: most,
  );
  @override
  Future<AgesOut> unknownAges() =>
      RustLib.instance.api.crateApiLibraryCoreUnknownAges(that: this);
  @override
  Future<List<TitleOut>> versions({
    required String key,
    required String language,
  }) => RustLib.instance.api.crateApiLibraryCoreVersions(
    that: this,
    key: key,
    language: language,
  );
  @override
  Future<List<TitleOut>> withPerson({
    required String name,
    required int most,
  }) => RustLib.instance.api.crateApiLibraryCoreWithPerson(
    that: this,
    name: name,
    most: most,
  );
}
class FarOutside implements Outside {
  @override
  void dispose() {}
  @override
  bool get isDisposed => false;
  @override
  Future<bool> ages({required Core core, required bool ask}) => RustLib
      .instance
      .api
      .crateApiDiscoverOutsideAges(that: this, core: core, ask: ask);
  @override
  Future<String?> checkMdblist({required String key}) => RustLib.instance.api
      .crateApiDiscoverOutsideCheckMdblist(that: this, key: key);
  @override
  Future<String?> checkTmdb({required String key}) => RustLib.instance.api
      .crateApiDiscoverOutsideCheckTmdb(that: this, key: key);
  @override
  Future<DeepOut> deep({
    required int kindOf,
    required String name,
    required int year,
  }) => RustLib.instance.api.crateApiDiscoverOutsideDeep(
    that: this,
    kindOf: kindOf,
    name: name,
    year: year,
  );
  @override
  Future<EpisodeDeep?> episode({
    required String name,
    required int year,
    required int season,
    required int number,
  }) => RustLib.instance.api.crateApiDiscoverOutsideEpisode(
    that: this,
    name: name,
    year: year,
    season: season,
    number: number,
  );
  @override
  Future<bool> fetch({required Core core}) =>
      RustLib.instance.api.crateApiDiscoverOutsideFetch(that: this, core: core);
  @override
  Future<FirstOut> first({required Core core}) =>
      RustLib.instance.api.crateApiDiscoverOutsideFirst(that: this, core: core);
  @override
  bool firstMade({required int hours}) => RustLib.instance.api
      .crateApiDiscoverOutsideFirstMade(that: this, hours: hours);
  @override
  Future<void> forget({required String who}) =>
      RustLib.instance.api.crateApiDiscoverOutsideForget(that: this, who: who);
  @override
  bool made({required int hours}) => RustLib.instance.api
      .crateApiDiscoverOutsideMade(that: this, hours: hours);
  @override
  Future<void> make({required Core core, required bool outside}) => RustLib
      .instance
      .api
      .crateApiDiscoverOutsideMake(that: this, core: core, outside: outside);
  @override
  Future<void> makeFirst({required Core core, required bool outside}) =>
      RustLib.instance.api.crateApiDiscoverOutsideMakeFirst(
        that: this,
        core: core,
        outside: outside,
      );
  @override
  Future<void> makeFor({
    required Core core,
    required String who,
    required List<String> seen,
    required bool outside,
  }) => RustLib.instance.api.crateApiDiscoverOutsideMakeFor(
    that: this,
    core: core,
    who: who,
    seen: seen,
    outside: outside,
  );
  @override
  Future<List<MarkOut>> marks({
    required int kindOf,
    required String name,
    required int year,
  }) => RustLib.instance.api.crateApiDiscoverOutsideMarks(
    that: this,
    kindOf: kindOf,
    name: name,
    year: year,
  );
  @override
  Future<List<NewsOut>> news({
    required Core core,
    required List<String> keys,
    required bool ask,
  }) => RustLib.instance.api.crateApiDiscoverOutsideNews(
    that: this,
    core: core,
    keys: keys,
    ask: ask,
  );
  @override
  Future<OwnListOut> ownLink({
    required List<LoginIn> logins,
    required String link,
  }) => RustLib.instance.api.crateApiDiscoverOutsideOwnLink(
    that: this,
    logins: logins,
    link: link,
  );
  @override
  Future<List<OwnListOut>> ownLists({required LoginIn login}) => RustLib
      .instance
      .api
      .crateApiDiscoverOutsideOwnLists(that: this, login: login);
  @override
  Future<bool> ownRate({
    required LoginIn login,
    required int kindOf,
    required String name,
    required int year,
    required int mark,
  }) => RustLib.instance.api.crateApiDiscoverOutsideOwnRate(
    that: this,
    login: login,
    kindOf: kindOf,
    name: name,
    year: year,
    mark: mark,
  );
  @override
  Future<ShelfOut> ownRow({
    required Core core,
    required String who,
    required List<LoginIn> logins,
    required OwnListOut list,
    required bool fetch,
  }) => RustLib.instance.api.crateApiDiscoverOutsideOwnRow(
    that: this,
    core: core,
    who: who,
    logins: logins,
    list: list,
    fetch: fetch,
  );
  @override
  Future<List<SeenThereOut>> ownSeen({
    required Core core,
    required LoginIn login,
  }) => RustLib.instance.api.crateApiDiscoverOutsideOwnSeen(
    that: this,
    core: core,
    login: login,
  );
  @override
  Future<bool> ownWatch({
    required LoginIn login,
    required String what,
    required String name,
    required int year,
    required int season,
    required int number,
    required double percent,
  }) => RustLib.instance.api.crateApiDiscoverOutsideOwnWatch(
    that: this,
    login: login,
    what: what,
    name: name,
    year: year,
    season: season,
    number: number,
    percent: percent,
  );
  @override
  Future<PersonOut?> person({
    required Core core,
    required String name,
    required int kindOf,
    required String work,
    required int year,
  }) => RustLib.instance.api.crateApiDiscoverOutsidePerson(
    that: this,
    core: core,
    name: name,
    kindOf: kindOf,
    work: work,
    year: year,
  );
  @override
  Future<SeasonDeep> season({
    required String name,
    required int year,
    required int number,
  }) => RustLib.instance.api.crateApiDiscoverOutsideSeason(
    that: this,
    name: name,
    year: year,
    number: number,
  );
  @override
  Future<List<SeasonDeep>> seasons({required String name, required int year}) =>
      RustLib.instance.api.crateApiDiscoverOutsideSeasons(
        that: this,
        name: name,
        year: year,
      );
  @override
  void setKeys({
    required String tmdb,
    required String omdb,
    required String trakt,
  }) => RustLib.instance.api.crateApiDiscoverOutsideSetKeys(
    that: this,
    tmdb: tmdb,
    omdb: omdb,
    trakt: trakt,
  );
  @override
  void setRegion({required String to}) =>
      RustLib.instance.api.crateApiDiscoverOutsideSetRegion(that: this, to: to);
  @override
  Future<List<ShelfOut>> shelves({required Core core, required String who}) =>
      RustLib.instance.api.crateApiDiscoverOutsideShelves(
        that: this,
        core: core,
        who: who,
      );
  @override
  Future<CodeOut> simklCode({required String id}) =>
      RustLib.instance.api.crateApiDiscoverOutsideSimklCode(that: this, id: id);
  @override
  Future<PassOut> simklRenew({required String id, required String refresh}) =>
      RustLib.instance.api.crateApiDiscoverOutsideSimklRenew(
        that: this,
        id: id,
        refresh: refresh,
      );
  @override
  Future<PassOut?> simklTry({required String id, required String device}) =>
      RustLib.instance.api.crateApiDiscoverOutsideSimklTry(
        that: this,
        id: id,
        device: device,
      );
  @override
  Future<ToldOut> told({
    required int kindOf,
    required String name,
    required int year,
  }) => RustLib.instance.api.crateApiDiscoverOutsideTold(
    that: this,
    kindOf: kindOf,
    name: name,
    year: year,
  );
  @override
  Future<CodeOut> traktCode({required String id}) =>
      RustLib.instance.api.crateApiDiscoverOutsideTraktCode(that: this, id: id);
  @override
  Future<PassOut> traktRenew({
    required String id,
    required String secret,
    required String refresh,
  }) => RustLib.instance.api.crateApiDiscoverOutsideTraktRenew(
    that: this,
    id: id,
    secret: secret,
    refresh: refresh,
  );
  @override
  Future<PassOut?> traktTry({
    required String id,
    required String secret,
    required String device,
  }) => RustLib.instance.api.crateApiDiscoverOutsideTraktTry(
    that: this,
    id: id,
    secret: secret,
    device: device,
  );
}
class FarDoor implements Door {
  @override
  void dispose() {}
  @override
  bool get isDisposed => false;
  @override
  Stream<MediaPlace> find({
    required List<String> own,
    required int shout,
    required int port,
  }) => RustLib.instance.api.crateApiSourcesDoorFind(
    that: this,
    own: own,
    shout: shout,
    port: port,
  );
  @override
  Future<MediaPlace> look({required String address}) => RustLib.instance.api
      .crateApiSourcesDoorLook(that: this, address: address);
  @override
  Future<List<MediaPerson>> people({required MediaPlace place}) =>
      RustLib.instance.api.crateApiSourcesDoorPeople(that: this, place: place);
  @override
  Future<List<PlexServerOut>> plexServers({int? person, required String pin}) =>
      RustLib.instance.api.crateApiSourcesDoorPlexServers(
        that: this,
        person: person,
        pin: pin,
      );
  @override
  Future<String> plexStart() =>
      RustLib.instance.api.crateApiSourcesDoorPlexStart(that: this);
  @override
  Future<List<MediaPerson>?> plexWait() =>
      RustLib.instance.api.crateApiSourcesDoorPlexWait(that: this);
  @override
  Future<String> quickStart({required MediaPlace place}) => RustLib.instance.api
      .crateApiSourcesDoorQuickStart(that: this, place: place);
  @override
  Future<bool> quickThere({required MediaPlace place}) => RustLib.instance.api
      .crateApiSourcesDoorQuickThere(that: this, place: place);
  @override
  Future<MediaPass?> quickWait({required MediaPlace place}) => RustLib
      .instance
      .api
      .crateApiSourcesDoorQuickWait(that: this, place: place);
  @override
  Future<MediaPass> signIn({
    required MediaPlace place,
    required String name,
    required String password,
  }) => RustLib.instance.api.crateApiSourcesDoorSignIn(
    that: this,
    place: place,
    name: name,
    password: password,
  );
  @override
  void stop() => RustLib.instance.api.crateApiSourcesDoorStop(that: this);
}

TitleOut _TitleOut(List a) => TitleOut(key: a[0] as String, kind: a[1] as int, name: a[2] as String, year: a[3] as int, genre: a[4] as String, rating: (a[5] as num).toDouble(), picture: a[6] as String, plot: a[7] as String, people: a[8] as String, versions: a[9] as int, label: a[10] as String, number: a[11] as int, archiveDays: a[12] as int, added: PlatformInt64Util.from((a[13] as num).toInt()), region: a[14] as String);
GroupOut _GroupOut(List a) => GroupOut(name: a[0] as String, code: a[1] as String, count: a[2] as int);
EpisodeOut _EpisodeOut(List a) => EpisodeOut(id: a[0] as String, season: a[1] as int, number: a[2] as int, name: a[3] as String, picture: a[4] as String, plot: a[5] as String, day: a[6] as String, seconds: a[7] as int, rating: (a[8] as num).toDouble(), times: a[9] as String, marks: [for (final x in a[10] as List) _MarkOut(x as List)]);
ScreensOut _ScreensOut(List a) => ScreensOut(used: a[0] as int, of: a[1] as int);
DetailsOut _DetailsOut(List a) => DetailsOut(plot: a[0] as String, people: a[1] as String, genre: a[2] as String, wide: a[3] as String, released: a[4] as String, seconds: a[5] as int, rating: (a[6] as num).toDouble(), times: a[7] as String, director: a[8] as String, tagline: a[9] as String, original: a[10] as String, studios: [for (final x in a[11] as List) x as String], age: a[12] as String, countries: [for (final x in a[13] as List) x as String], roles: [for (final x in a[14] as List) _RoleOut(x as List)], logo: a[15] as String, wides: [for (final x in a[16] as List) x as String], marks: [for (final x in a[17] as List) _MarkOut(x as List)], awards: [for (final x in a[18] as List) _AwardOut(x as List)], from: [for (final x in a[19] as List) ((x as List)[0] as String, x[1] as String)], extras: [for (final x in a[20] as List) _ExtraOut(x as List)]);
ProgrammeOut _ProgrammeOut(List a) => ProgrammeOut(name: a[0] as String, plot: a[1] as String, start: PlatformInt64Util.from((a[2] as num).toInt()), stop: PlatformInt64Util.from((a[3] as num).toInt()));
AiringOut _AiringOut(List a) => AiringOut(channel: _TitleOut(a[0] as List), programme: _ProgrammeOut(a[1] as List));
Counts _Counts(List a) => Counts(channels: a[0] as int, movies: a[1] as int, shows: a[2] as int);
StepOut _StepOut(List a) => StepOut(step: a[0] as int, count: a[1] as int, done: a[2] as bool, failed: a[3] as bool, words: a[4] as String, facts: a[5] == null ? null : _Facts(a[5] as List));
Facts _Facts(List a) => Facts(address: a[0] as String, zone: a[1] as String, hlsOnly: a[2] as bool, ends: PlatformInt64Util.from((a[3] as num).toInt()), screens: a[4] as int);
FoundOut _FoundOut(List a) => FoundOut(titles: [for (final x in a[0] as List) _TitleOut(x as List)], others: [for (final x in a[1] as List) _TitleOut(x as List)], instead: a[2] == null ? null : a[2] as String);
PlayOut _PlayOut(List a) => PlayOut(url: a[0] as String, agent: a[1] as String, referer: a[2] as String, more: a[3] == null ? null : _MoreOut(a[3] as List));
MoreOut _MoreOut(List a) => MoreOut(headers: [for (final x in a[0] as List) ((x as List)[0] as String, x[1] as String)], subtitles: [for (final x in a[1] as List) _BesideOut(x as List)], times: a[2] as String, chapters: [for (final x in a[3] as List) _ChapterOut(x as List)], timeline: a[4] == null ? null : _TimelineOut(a[4] as List), bits: PlatformInt64Util.from((a[5] as num).toInt()), high: a[6] as int, makes: a[7] as bool, why: a[8] as String, session: a[9] == null ? null : _SessionOut(a[9] as List));
BesideOut _BesideOut(List a) => BesideOut(url: a[0] as String, language: a[1] as String, name: a[2] as String);
ChapterOut _ChapterOut(List a) => ChapterOut(name: a[0] as String, ms: PlatformInt64Util.from((a[1] as num).toInt()), picture: a[2] as String);
SessionOut _SessionOut(List a) => SessionOut(service: a[0] as int, item: a[1] as String, source: a[2] as String, play: a[3] as String, live: a[4] as String, converted: a[5] as bool);
SeenOut _SeenOut(List a) => SeenOut(title: _TitleOut(a[0] as List), version: a[1] as String, episode: a[2] == null ? null : _EpisodeOut(a[2] as List), at: PlatformInt64Util.from((a[3] as num).toInt()), length: PlatformInt64Util.from((a[4] as num).toInt()), done: a[5] as bool, when: PlatformInt64Util.from((a[6] as num).toInt()), next: a[7] as bool);
CategoryOut _CategoryOut(List a) => CategoryOut(key: a[0] as String, service: a[1] as int, kind: a[2] as int, name: a[3] as String, language: a[4] as String, groups: [for (final x in a[5] as List) x as String], count: a[6] as int, adult: a[7] as bool);
AgesOut _AgesOut(List a) => AgesOut(unknown: a[0] as int, all: a[1] as int);
CardOut _CardOut(List a) => CardOut(title: _TitleOut(a[0] as List), quality: a[1] as String, languages: a[2] as String);
RowOut _RowOut(List a) => RowOut(name: a[0] as String, code: a[1] as String, cards: [for (final x in a[2] as List) _CardOut(x as List)]);
AppOut _AppOut(List a) => AppOut(code: a[0] as String, name: a[1] as String, colour: a[2] as int, count: a[3] as int, top: [for (final x in a[4] as List) _CardOut(x as List)]);
FrontOut _FrontOut(List a) => FrontOut(forYou: [for (final x in a[0] as List) _CardOut(x as List)], rated: [for (final x in a[1] as List) _CardOut(x as List)], newest: [for (final x in a[2] as List) _CardOut(x as List)], known: [for (final x in a[3] as List) _CardOut(x as List)], apps: [for (final x in a[4] as List) _AppOut(x as List)], genres: [for (final x in a[5] as List) _RowOut(x as List)]);
ChoicesOut _ChoicesOut(List a) => ChoicesOut(genres: [for (final x in a[0] as List) _GroupOut(x as List)], apps: [for (final x in a[1] as List) _GroupOut(x as List)], categories: [for (final x in a[2] as List) _GroupOut(x as List)], languages: [for (final x in a[3] as List) _GroupOut(x as List)]);
PageOut _PageOut(List a) => PageOut(cards: [for (final x in a[0] as List) _CardOut(x as List)], count: a[1] as int);
ShelfOut _ShelfOut(List a) => ShelfOut(page: a[0] as int, name: a[1] as String, note: a[2] as String, group: a[3] as String, titles: [for (final x in a[4] as List) _TitleOut(x as List)], notes: [for (final x in a[5] as List) x as String]);
MarkOut _MarkOut(List a) => MarkOut(from: a[0] as String, value: a[1] as String, ten: (a[2] as num).toDouble(), votes: a[3] as int);
ReviewOut _ReviewOut(List a) => ReviewOut(who: a[0] as String, from: a[1] as String, day: a[2] as String, text: a[3] as String, mark: a[4] as int);
ToldOut _ToldOut(List a) => ToldOut(marks: [for (final x in a[0] as List) _MarkOut(x as List)], reviews: [for (final x in a[1] as List) _ReviewOut(x as List)], critics: [for (final x in a[2] as List) x as String], plot: a[3] as String, wide: a[4] as String, trailer: a[5] as String, cast: [for (final x in a[6] as List) x as String], director: a[7] as String, from: [for (final x in a[8] as List) x as String]);
NewsOut _NewsOut(List a) => NewsOut(key: a[0] as String, words: a[1] as String, added: PlatformInt64Util.from((a[2] as num).toInt()));
HeroOut _HeroOut(List a) => HeroOut(title: _TitleOut(a[0] as List), word: a[1] as String, wide: a[2] as String, plot: a[3] as String, trailer: a[4] as String);
SoonOut _SoonOut(List a) => SoonOut(id: a[0] as int, name: a[1] as String, date: a[2] as String, genre: a[3] as String, about: a[4] as String, wide: a[5] as String, poster: a[6] as String, trailer: a[7] as String);
FirstOut _FirstOut(List a) => FirstOut(latest: [for (final x in a[0] as List) _HeroOut(x as List)], top: [for (final x in a[1] as List) _TitleOut(x as List)], soon: [for (final x in a[2] as List) _SoonOut(x as List)], awards: [for (final x in a[3] as List) _TitleOut(x as List)], short: [for (final x in a[4] as List) _TitleOut(x as List)]);
TonightOut _TonightOut(List a) => TonightOut(channel: _TitleOut(a[0] as List), film: _TitleOut(a[1] as List), name: a[2] as String, start: PlatformInt64Util.from((a[3] as num).toInt()), stop: PlatformInt64Util.from((a[4] as num).toInt()), plot: a[5] as String);
EventOut _EventOut(List a) => EventOut(home: a[0] as String, away: a[1] as String, league: a[2] as String, sport: a[3] as String, start: PlatformInt64Util.from((a[4] as num).toInt()), stop: PlatformInt64Util.from((a[5] as num).toInt()), on_: [for (final x in a[6] as List) _EventPlaceOut(x as List)]);
EventPlaceOut _EventPlaceOut(List a) => EventPlaceOut(channel: _TitleOut(a[0] as List), start: PlatformInt64Util.from((a[1] as num).toInt()), stop: PlatformInt64Util.from((a[2] as num).toInt()));
PlaceOut _PlaceOut(List a) => PlaceOut(title: _TitleOut(a[0] as List), version: a[1] as String);
AddressOut _AddressOut(List a) => AddressOut(address: a[0] as String, works: a[1] as bool, ms: a[2] as int, words: a[3] as String);
CodeOut _CodeOut(List a) => CodeOut(device: a[0] as String, code: a[1] as String, address: a[2] as String, every: a[3] as int, lasts: a[4] as int);
PassOut _PassOut(List a) => PassOut(token: a[0] as String, refresh: a[1] as String, lasts: a[2] as int);
RoleOut _RoleOut(List a) => RoleOut(id: a[0] as String, name: a[1] as String, part_: a[2] as String, kind: a[3] as String, picture: a[4] as String);
AwardOut _AwardOut(List a) => AwardOut(name: a[0] as String, year: a[1] as int, won: a[2] as bool, of: a[3] as String);
EpisodeDeep _EpisodeDeep(List a) => EpisodeDeep(season: a[0] as int, number: a[1] as int, name: a[2] as String, about: a[3] as String, date: a[4] as String, minutes: a[5] as int, still: a[6] as String, stills: [for (final x in a[7] as List) x as String], marks: [for (final x in a[8] as List) _MarkOut(x as List)], finale: a[9] as String, guests: [for (final x in a[10] as List) _RoleOut(x as List)], director: [for (final x in a[11] as List) x as String], writer: [for (final x in a[12] as List) x as String], reviews: [for (final x in a[13] as List) _ReviewOut(x as List)], from: [for (final x in a[14] as List) x as String]);
SeasonDeep _SeasonDeep(List a) => SeasonDeep(number: a[0] as int, name: a[1] as String, about: a[2] as String, picture: a[3] as String, date: a[4] as String, ended: a[5] as String, marks: [for (final x in a[6] as List) _MarkOut(x as List)], episodes: [for (final x in a[7] as List) _EpisodeDeep(x as List)], from: [for (final x in a[8] as List) x as String]);
MoneyOut _MoneyOut(List a) => MoneyOut(amount: PlatformInt64Util.from((a[0] as num).toInt()), currency: a[1] as String, place: a[2] as String);
NextOut _NextOut(List a) => NextOut(season: a[0] as int, number: a[1] as int, name: a[2] as String, date: a[3] as String);
DeepOut _DeepOut(List a) => DeepOut(awards: [for (final x in a[0] as List) _AwardOut(x as List)], budget: [for (final x in a[1] as List) _MoneyOut(x as List)], income: [for (final x in a[2] as List) _MoneyOut(x as List)], languages: [for (final x in a[3] as List) x as String], countries: [for (final x in a[4] as List) x as String], places: [for (final x in a[5] as List) x as String], after: [for (final x in a[6] as List) x as String], music: [for (final x in a[7] as List) x as String], companies: [for (final x in a[8] as List) x as String], state: a[9] as String, on_: a[10] as String, next: a[11] == null ? null : _NextOut(a[11] as List), from: [for (final x in a[12] as List) x as String]);
WorkOut _WorkOut(List a) => WorkOut(title: a[0] == null ? null : _TitleOut(a[0] as List), kind: a[1] as int, name: a[2] as String, year: a[3] as int, part_: a[4] as String, jobs: [for (final x in a[5] as List) x as String], marks: [for (final x in a[6] as List) _MarkOut(x as List)]);
PersonOut _PersonOut(List a) => PersonOut(name: a[0] as String, sure: a[1] as bool, born: a[2] as String, bornIn: a[3] as String, died: a[4] as String, diedIn: a[5] as String, about: a[6] as String, jobs: [for (final x in a[7] as List) x as String], awards: [for (final x in a[8] as List) _AwardOut(x as List)], works: [for (final x in a[9] as List) _WorkOut(x as List)], picture: a[10] as String, credit: a[11] as String, from: [for (final x in a[12] as List) x as String]);
SomeoneOut _SomeoneOut(List a) => SomeoneOut(name: a[0] as String, about: a[1] as String, picture: a[2] as String, born: a[3] as String, died: a[4] as String, place: a[5] as String, titles: [for (final x in a[6] as List) _TitleOut(x as List)]);
ExtraOut _ExtraOut(List a) => ExtraOut(id: a[0] as String, name: a[1] as String, kind: a[2] as String, seconds: a[3] as int, picture: a[4] as String, url: a[5] as String);
SetOut _SetOut(List a) => SetOut(id: a[0] as String, name: a[1] as String, about: a[2] as String, picture: a[3] as String, wide: a[4] as String, titles: [for (final x in a[5] as List) _TitleOut(x as List)], seconds: a[6] as int);
TimelineOut _TimelineOut(List a) => TimelineOut(sheets: [for (final x in a[0] as List) x as String], width: a[1] as int, height: a[2] as int, across: a[3] as int, down: a[4] as int, every: PlatformInt64Util.from((a[5] as num).toInt()), count: a[6] as int);
MediaPlace _MediaPlace(List a) => MediaPlace(address: a[0] as String, id: a[1] as String, name: a[2] as String, version: a[3] as String, emby: a[4] as bool, plex: a[5] as bool);
MediaPerson _MediaPerson(List a) => MediaPerson(name: a[0] as String, picture: a[1] as String, password: a[2] as bool);
MediaPass _MediaPass(List a) => MediaPass(user: a[0] as String, userId: a[1] as String, token: a[2] as String);
PlexServerOut _PlexServerOut(List a) => PlexServerOut(place: _MediaPlace(a[0] as List), addresses: [for (final x in a[1] as List) x as String], pass: _MediaPass(a[2] as List));
OwnListOut _OwnListOut(List a) => OwnListOut(from: a[0] as String, id: a[1] as String, name: a[2] as String, count: a[3] as int);
SeenThereOut _SeenThereOut(List a) => SeenThereOut(title: _TitleOut(a[0] as List), when: a[1] as String, episodes: [for (final x in a[2] as List) ((x as List)[0] as int, x[1] as int)]);
RuleOut _RuleOut(List a) => RuleOut(key: a[0] as String, value: a[1] == null ? null : a[1] as String);
OwnOut _OwnOut(List a) => OwnOut(id: a[0] as String, name: a[1] as String, count: a[2] as int);
HiddenOut _HiddenOut(List a) => HiddenOut(channels: [for (final x in a[0] as List) _TitleOut(x as List)], groups: [for (final x in a[1] as List) _GroupOut(x as List)]);
SaidOut _SaidOut(List a) => SaidOut(title: _TitleOut(a[0] as List), called: a[1] as String, name: a[2] == null ? null : a[2] as String, guide: a[3] == null ? null : a[3] as String, shift: a[4] == null ? null : a[4] as int, gain: a[5] == null ? null : a[5] as int, past: a[6] == null ? null : a[6] as int);
GuideOut _GuideOut(List a) => GuideOut(id: a[0] as String, name: a[1] as String);
List _ofLoginIn(LoginIn x) => [x.from, x.id, x.token];
List _ofOwnListOut(OwnListOut x) => [x.from, x.id, x.name, x.count];
List _ofAskOut(AskOut x) => [x.codes, x.quality, x.year, x.rating, x.order];
List _ofWants(Wants x) => [x.merge, x.bestFirst, x.adult, x.hidden, [for (final x in x.guides) _ofGuideIn(x)], x.guideDays, x.languages];
List _ofGuideIn(GuideIn x) => [x.service, x.link];
List _ofWantedOut(WantedOut x) => [x.name, x.year];
List _ofSessionOut(SessionOut x) => [x.service, x.item, x.source, x.play, x.live, x.converted];
List _ofPlaceIn(PlaceIn x) => [x.key, x.version, x.kind, x.name, x.year];
List _ofMediaPlace(MediaPlace x) => [x.address, x.id, x.name, x.version, x.emby, x.plex];
List _ofRuleIn(RuleIn x) => [x.key, x.value];
List _ofSidIn(SidIn x) => [x.service, x.sid];
