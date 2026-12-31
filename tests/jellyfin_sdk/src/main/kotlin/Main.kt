// The official Kotlin SDK of Jellyfin against LectusPlay Home. It is strict: an answer without a field that Jellyfin always sends, or of another type, is an exception.
// Arguments: the address, a name and its password. Each call is one line; the end is the number of those that did not work.
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import org.jellyfin.sdk.api.client.Response
import org.jellyfin.sdk.api.client.extensions.*
import org.jellyfin.sdk.api.sockets.SocketApiState
import org.jellyfin.sdk.createJellyfin
import org.jellyfin.sdk.model.ClientInfo
import org.jellyfin.sdk.model.DeviceInfo
import org.jellyfin.sdk.model.api.*
import org.jellyfin.sdk.model.serializer.toUUIDOrNull

var bad = 0

/** One call, and what must be true of its answer. */
suspend fun <T> ask(what: String, call: suspend () -> T, good: (T) -> Boolean = { true }): T? = try {
    val a = call()
    if (good(a)) println("  $what") else { bad++; println("! $what: ${a.toString().take(1500)}") }
    a
} catch (e: Exception) {
    bad++
    println("! $what: ${generateSequence<Throwable>(e) { it.cause }.joinToString(" / ") { "${it::class.simpleName}: ${it.message?.take(400)}" }}")
    null
}

/** What the SDK gives only an address for. (It has a call for subtitles, but reads the answer as JSON, which it never is.) */
fun get(address: String, token: String?): ByteArray = java.net.URI(address).toURL().openConnection().apply { setRequestProperty("Authorization", "MediaBrowser Token=\"$token\"") }.getInputStream().use { it.readAllBytes() }

fun main(args: Array<String>) = runBlocking {
    val (address, name, password) = args
    val jellyfin = createJellyfin { clientInfo = ClientInfo("SDK test", "1.0"); deviceInfo = DeviceInfo("sdk-test-box", "Test box") }
    val api = jellyfin.createApi(address)
    ask("the server is one to recommend", { jellyfin.discovery.getRecommendedServers(listOf(address)).toList() }) { l -> l.size == 1 && l[0].issues.none { "Product" in it.toString() || "Missing" in it.toString() } }
    ask("public info", { api.systemApi.getPublicSystemInfo().content }) { it.productName == "Jellyfin Server" && it.startupWizardCompleted == true }
    ask("ping", { api.systemApi.getPingSystem().content })
    ask("branding", { api.brandingApi.getBrandingOptions().content })
    ask("public users", { api.userApi.getPublicUsers().content })
    ask("Quick Connect is on", { api.authenticationApi.getQuickConnectEnabled().content }) { it }
    try {
        api.authenticationApi.authenticateUserByName(AuthenticateUserByName(username = name, pw = "wrong"))
        bad++; println("! a wrong password gets in")
    } catch (e: Exception) { println("  a wrong password: ${e.message}") }
    val me = ask("sign-in", { api.authenticationApi.authenticateUserByName(AuthenticateUserByName(username = name, pw = password)).content }) { it.accessToken != null && it.user?.name == name } ?: return@runBlocking done()
    api.update(accessToken = me.accessToken)
    val who = me.user!!.id

    // Somebody else comes in with digits.
    val other = jellyfin.createApi(address, deviceInfo = DeviceInfo("sdk-test-two", "Second box"))
    ask("Quick Connect", {
        val q = other.authenticationApi.initiateQuickConnect().content
        check(!other.authenticationApi.getQuickConnectState(q.secret).content.authenticated)
        check(api.authenticationApi.authorizeQuickConnect(q.code).content)
        check(other.authenticationApi.getQuickConnectState(q.secret).content.authenticated)
        other.authenticationApi.authenticateWithQuickConnect(QuickConnectDto(q.secret)).content
    }) { it.user?.id == who }

    ask("system", { api.systemApi.getSystemInfo().content })
    ask("endpoint", { api.systemApi.getEndpointInfo().content })
    ask("time", { api.systemApi.getUtcTime().content })
    ask("me", { api.userApi.getCurrentUser().content }) { it.id == who && it.policy != null && it.configuration != null }
    ask("a user", { api.userApi.getUserById(who).content }) { it.name == name }
    ask("users", { api.userApi.getUsers().content }) { it.isNotEmpty() }
    ask("cultures", { api.localizationApi.getCultures().content })
    ask("countries", { api.localizationApi.getCountries().content })
    ask("languages", { api.localizationApi.getLocalizationOptions().content })
    ask("ages", { api.localizationApi.getParentalRatings().content })
    ask("capabilities", { api.sessionApi.postFullCapabilities(data = ClientCapabilitiesDto(listOf(MediaType.VIDEO, MediaType.AUDIO), listOf(GeneralCommandType.DISPLAY_MESSAGE), supportsMediaControl = true, supportsPersistentIdentifier = true)).status }) { it == 204 }
    val p = ask("display preferences", { api.displayPreferenceApi.getDisplayPreferences(displayPreferencesId = "usersettings", client = "sdk", userId = who).content })
    if (p != null) ask("display preferences, kept", {
        api.displayPreferenceApi.updateDisplayPreferences(displayPreferencesId = "usersettings", client = "sdk", userId = who, data = p.copy(customPrefs = mapOf("a" to "b")))
        api.displayPreferenceApi.getDisplayPreferences(displayPreferencesId = "usersettings", client = "sdk", userId = who).content
    }) { it.customPrefs["a"] == "b" }

    // Lists.
    val views = ask("views", { api.userViewApi.getUserViews(who).content }) { it.items.isNotEmpty() }?.items.orEmpty()
    ask("grouping", { api.userViewApi.getGroupingOptions(who).content })
    ask("folders", { api.libraryApi.getMediaFolders().content }) { it.items.isNotEmpty() }
    ask("the root", { api.libraryApi.getRootFolder(who).content })
    val every = ItemFields.entries
    val all = ask("everything with all fields", { api.libraryApi.getItems(userId = who, recursive = true, fields = every).content }) { it.totalRecordCount == it.items.size && it.items.size > 4 }?.items.orEmpty()
    val films = ask("films", { api.libraryApi.getItems(userId = who, recursive = true, includeItemTypes = listOf(BaseItemKind.MOVIE), sortBy = listOf(ItemSortBy.SORT_NAME), sortOrder = listOf(SortOrder.ASCENDING), fields = every, enableImageTypes = ImageType.entries, imageTypeLimit = 1).content }) { it.items.size == 2 }?.items.orEmpty()
    val gate = films.first { it.name == "The Copper Gate" }
    ask("one side of two", { api.libraryApi.getItems(userId = who, recursive = true, includeItemTypes = listOf(BaseItemKind.MOVIE), startIndex = 1, limit = 1).content }) { it.items.size == 1 && it.totalRecordCount == 2 && it.startIndex == 1 }
    for (v in views) ask("in ${v.name}", { api.libraryApi.getItems(userId = who, parentId = v.id).content }) { it.items.isNotEmpty() }
    for (s in ItemSortBy.entries) ask("by $s", { api.libraryApi.getItems(userId = who, recursive = true, includeItemTypes = listOf(BaseItemKind.MOVIE), sortBy = listOf(s), sortOrder = listOf(SortOrder.DESCENDING)).content }) { it.items.size == 2 }
    for (f in ItemFilter.entries) ask("only $f", { api.libraryApi.getItems(userId = who, recursive = true, filters = listOf(f)).content })
    ask("a genre and a year", { api.libraryApi.getItems(userId = who, recursive = true, genres = listOf("Drama"), years = listOf(1994), hasSubtitles = true).content }) { it.items.map { it.id } == listOf(gate.id) }
    ask("newest", { api.libraryApi.getLatestMedia(userId = who, fields = every, limit = 10, groupItems = true).content }) { it.isNotEmpty() }
    ask("counts", { api.libraryApi.getItemCounts(who).content }) { it.movieCount == 2 && it.episodeCount == 2 }
    ask("filters", { api.filterApi.getQueryFilters(userId = who).content })
    ask("filters, the old way", { api.filterApi.getQueryFiltersLegacy(userId = who).content })
    val genres = ask("genres", { api.genreApi.getGenres(userId = who).content }) { it.items.isNotEmpty() }?.items.orEmpty()
    genres.firstOrNull()?.let { g -> ask("a genre", { api.genreApi.getGenre(g.name!!, who).content }) { it.id == g.id } }
    val people = ask("people", { api.personApi.getPersons(userId = who).content }) { it.items.isNotEmpty() }?.items.orEmpty()
    people.firstOrNull()?.let { g ->
        ask("a person", { api.personApi.getPerson(g.name!!, who).content }) { it.id == g.id }
        ask("films of a person", { api.libraryApi.getItems(userId = who, recursive = true, personIds = listOf(g.id)).content }) { it.items.isNotEmpty() }
    }
    ask("studios", { api.studioApi.getStudios(userId = who).content })
    ask("years", { api.yearApi.getYears(userId = who).content }) { it.items.isNotEmpty() }
    ask("a year", { api.yearApi.getYear(1994, who).content })

    // Music, photos and books.
    val artists = ask("artists", { api.artistApi.getArtists(userId = who, fields = every).content }) { it.items.size == 2 }?.items.orEmpty()
    ask("album artists", { api.artistApi.getAlbumArtists(userId = who).content }) { it.items.size == 2 }
    ask("an artist", { api.artistApi.getArtistByName("Ida Marsh", who).content }) { it.id == artists[0].id && it.type == BaseItemKind.MUSIC_ARTIST }
    val album = ask("albums of an artist", { api.libraryApi.getItems(userId = who, recursive = true, includeItemTypes = listOf(BaseItemKind.MUSIC_ALBUM), albumArtistIds = listOf(artists[0].id), fields = every).content }) { it.items.size == 1 }!!.items[0]
    val song = ask("songs of an album", { api.libraryApi.getItems(userId = who, parentId = album.id, sortBy = listOf(ItemSortBy.PARENT_INDEX_NUMBER, ItemSortBy.INDEX_NUMBER), fields = every).content }) { it.items.map { it.indexNumber } == listOf(1, 2) && it.items.all { it.albumId == album.id } }!!.items[0]
    ask("words of a song", { api.lyricApi.getLyrics(song.id).content }) { it.metadata.isSynced == true && it.lyrics.size == 2 }
    ask("a mix", { api.instantMixApi.getInstantMixFromSong(song.id, userId = who, limit = 10).content }) { it.items.size == 2 && it.items[0].id == song.id }
    ask("a genre of music", { api.musicGenreApi.getMusicGenre("Folk", who).content }) { it.type == BaseItemKind.MUSIC_GENRE }
    ask("how a song plays", { api.mediaInfoApi.getPlaybackInfo(song.id, who).content }) { it.mediaSources.size == 1 }
    ask("a song", { get(api.audioApi.getUniversalAudioStreamUrl(song.id, container = listOf("mp3", "flac")), me.accessToken).decodeToString(0, 4) }) { it == "fLaC" }
    ask("a song made into another", { get(api.audioApi.getUniversalAudioStreamUrl(song.id, container = listOf("mp3"), audioCodec = "aac"), me.accessToken).size }) { it > 50_000 }
    ask("a photo", { api.libraryApi.getItem(all.first { it.type == BaseItemKind.PHOTO }.id, who).content }) { it.cameraModel == "Box 1" && it.latitude != null }
    ask("search", { api.searchApi.getSearchHints(searchTerm = "copper", userId = who).content }) { it.searchHints.isNotEmpty() }
    ask("search in the lists", { api.libraryApi.getItems(userId = who, recursive = true, searchTerm = "lantern").content }) { it.items.isNotEmpty() }
    ask("suggestions", { api.suggestionApi.getSuggestions(userId = who).content })
    ask("films to recommend", { api.movieApi.getMovieRecommendations(userId = who).content })
    ask("live TV", { api.liveTvApi.getLiveTvInfo().content })
    ask("channels", { api.liveTvApi.getLiveTvChannels(userId = who).content })
    ask("recordings", { api.liveTvApi.getRecordings(userId = who).content })
    ask("what is on", { api.liveTvApi.getRecommendedPrograms(userId = who).content })

    // One title.
    for (i in all) ask("details of ${i.type} ${i.name}", { api.libraryApi.getItem(i.id, who).content }) { it.id == i.id && it.type == i.type }
    ask("details of the film", { api.libraryApi.getItem(gate.id, who).content }) { it.people?.size == 2 && it.mediaSources?.size == 1 && it.runTimeTicks != null }
    ask("ancestors", { api.libraryApi.getAncestors(gate.id, who).content })
    ask("alike", { api.libraryApi.getSimilarItems(gate.id, userId = who).content })
    ask("extras", { api.libraryApi.getSpecialFeatures(gate.id, who).content })
    ask("trailers", { api.libraryApi.getLocalTrailers(gate.id, who).content })
    ask("intros", { api.libraryApi.getIntros(gate.id, who).content })
    ask("theme", { api.libraryApi.getThemeMedia(gate.id, who).content })
    ask("marks", { api.mediaSegmentApi.getItemSegments(gate.id).content })
    ask("a poster", { api.imageApi.getItemImage(gate.id, ImageType.PRIMARY, tag = gate.imageTags?.get(ImageType.PRIMARY), maxWidth = 200).content.size }) { it > 500 }
    ask("pictures", { api.imageApi.getItemImageInfos(gate.id).content })

    // Shows.
    val show = all.first { it.type == BaseItemKind.SERIES }
    val seasons = ask("seasons", { api.showApi.getSeasons(show.id, userId = who, fields = every).content }) { it.items.size == 1 }?.items.orEmpty()
    val parts = ask("episodes", { api.showApi.getEpisodes(show.id, userId = who, seasonId = seasons.first().id, fields = every).content }) { it.items.size == 2 }?.items.orEmpty()
    ask("upcoming", { api.showApi.getUpcomingEpisodes(userId = who).content })

    // Playing.
    val can = DeviceProfile(
        name = "test", maxStreamingBitrate = 100_000_000,
        directPlayProfiles = listOf(DirectPlayProfile("mkv,mp4", "aac", "h264", DlnaProfileType.VIDEO)),
        transcodingProfiles = listOf(TranscodingProfile("ts", DlnaProfileType.VIDEO, "h264", "aac", MediaStreamProtocol.HLS, conditions = listOf())),
        containerProfiles = listOf(), codecProfiles = listOf(), subtitleProfiles = listOf(SubtitleProfile("srt", SubtitleDeliveryMethod.EXTERNAL)),
    )
    val info = ask("how it plays", { api.mediaInfoApi.getPostedPlaybackInfo(gate.id, PlaybackInfoDto(userId = who, deviceProfile = can)).content }) { it.mediaSources.single().supportsDirectPlay && it.playSessionId != null }
    ask("how it plays, asked plainly", { api.mediaInfoApi.getPlaybackInfo(gate.id, who).content }) { it.mediaSources.size == 1 }
    ask("how it plays, converted", { api.mediaInfoApi.getPostedPlaybackInfo(gate.id, PlaybackInfoDto(userId = who, deviceProfile = can.copy(directPlayProfiles = listOf()), enableDirectPlay = false, enableDirectStream = false)).content }) { it.mediaSources.single().transcodingUrl != null }
    ask("the film", { get(api.videoApi.getVideoStreamUrl(gate.id, static = true, mediaSourceId = info?.mediaSources?.first()?.id), me.accessToken).size }) { it > 10_000 }
    val source = info!!.mediaSources.first()
    source.mediaStreams!!.firstOrNull { it.type == MediaStreamType.SUBTITLE }?.let { s ->
        ask("subtitles", { get(api.subtitleApi.getSubtitleUrl(gate.id, source.id!!, s.index, "vtt"), me.accessToken).decodeToString() }) { "Hello" in it }
    }
    ask("begun", { api.sessionApi.reportPlaybackStart(PlaybackStartInfo(canSeek = true, itemId = gate.id, isPaused = false, isMuted = false, playMethod = PlayMethod.DIRECT_PLAY, repeatMode = RepeatMode.REPEAT_NONE, playbackOrder = PlaybackOrder.DEFAULT, playSessionId = info.playSessionId, mediaSourceId = source.id)).status }) { it == 204 }
    ask("sessions", { api.sessionApi.getSessions().content }) { l -> l.any { it.nowPlayingItem?.id == gate.id } }
    ask("on its way", { api.sessionApi.reportPlaybackProgress(PlaybackProgressInfo(canSeek = true, itemId = gate.id, isPaused = false, isMuted = false, positionTicks = 250_000_000, playMethod = PlayMethod.DIRECT_PLAY, repeatMode = RepeatMode.REPEAT_NONE, playbackOrder = PlaybackOrder.DEFAULT, playSessionId = info.playSessionId, mediaSourceId = source.id)).status }) { it == 204 }
    ask("ended", { api.sessionApi.reportPlaybackStopped(PlaybackStopInfo(itemId = gate.id, positionTicks = 250_000_000, failed = false, playSessionId = info.playSessionId, mediaSourceId = source.id)).status }) { it == 204 }
    ask("resume", { api.libraryApi.getResumeItems(userId = who, fields = every, mediaTypes = listOf(MediaType.VIDEO)).content }) { it.items.firstOrNull()?.userData?.playbackPositionTicks == 250_000_000L }
    ask("seen", { api.userDataApi.markPlayedItem(parts[0].id, who).content }) { it.played }
    ask("next up", { api.showApi.getNextUp(userId = who, fields = every).content }) { it.items.map { it.id } == listOf(parts[1].id) }
    ask("not seen", { api.userDataApi.markUnplayedItem(parts[0].id, who).content }) { !it.played }
    ask("a heart", { api.userDataApi.markFavoriteItem(gate.id, who).content }) { it.isFavorite }
    ask("what is known of it", { api.userDataApi.getItemUserData(gate.id, who).content }) { it?.isFavorite == true }
    ask("no heart", { api.userDataApi.unmarkFavoriteItem(gate.id, who).content }) { !it.isFavorite }

    // Playlists.
    val list = ask("a new playlist", { api.playlistApi.createPlaylist(CreatePlaylistDto("Rainy days", listOf(gate.id), who, MediaType.VIDEO, listOf(), false)).content })?.id?.toUUIDOrNull()
    if (list != null) {
        ask("more in it", { api.playlistApi.addItemToPlaylist(list, listOf(parts[0].id), userId = who).status }) { it == 204 }
        val l = ask("what is in it", { api.playlistApi.getPlaylistItems(list, userId = who, fields = every).content }) { it.items.size == 2 }?.items.orEmpty()
        ask("the playlist", { api.playlistApi.getPlaylist(list).content })
        if (l.size == 2) {
            ask("another order", { api.playlistApi.moveItem(list.toString(), l[1].playlistItemId!!, 0); api.playlistApi.getPlaylistItems(list, userId = who).content }) { it.items.first().id == parts[0].id }
            ask("one less", { api.playlistApi.removeItemFromPlaylist(list.toString(), listOf(l[0].playlistItemId!!)); api.playlistApi.getPlaylistItems(list, userId = who).content }) { it.items.size == 1 }
        }
        ask("playlists", { api.libraryApi.getItems(userId = who, recursive = true, includeItemTypes = listOf(BaseItemKind.PLAYLIST)).content }) { it.items.size == 1 }
    }

    // It is only open while somebody listens, and stands when the first message came.
    val listens = launch { api.webSocket.subscribe(LibraryChangedMessage::class).collect {} }
    ask("the socket", { withTimeout(8000) { api.webSocket.state.first { it is SocketApiState.Connected } } })
    listens.cancel()
    ask("the end of a session", { api.sessionApi.reportSessionEnded().status }) { it == 204 }
    delay(100)
    ask("then the token is gone", { try { api.userApi.getCurrentUser(); "in" } catch (e: Exception) { "out" } }) { it == "out" }
    done()
}

fun done() {
    println(if (bad == 0) "all of it" else "$bad did not work")
    System.exit(if (bad == 0) 0 else 1)
}
