package dev.couch.browser;

import android.media.MediaCodecInfo;
import android.media.MediaCodecList;
import android.net.Uri;

import androidx.media3.common.C;
import androidx.media3.common.MediaItem;
import androidx.media3.common.MimeTypes;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.IOException;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;
import java.util.Locale;

/** Something that plays from the user's own server: how it is best opened here, what lies beside it, and what the server is told meanwhile. */
@androidx.media3.common.util.UnstableApi
final class Playing {
    /** Heights the server can bring a film down to, and the bits a second that go with them. */
    private static final int[] LOWER = {1080, 720, 480};
    private static final int[] BITS = {12000000, 5000000, 2000000};
    private static final int ALL = 400000000;

    final TvDb.Service service;
    final String url;
    /** The server makes a stream of its own from it. */
    final boolean converted;
    final List<MediaItem.SubtitleConfiguration> subtitles = new ArrayList<>();
    private final String item, source, session, live;
    private boolean told;                   // that it began
    /** The small pictures along it, once known. */
    volatile Sheets sheets;
    private boolean over;

    private Playing(TvDb.Service s, String url, boolean converted, String item, String source, String session, String live) {
        service = s; this.url = url; this.converted = converted; this.item = item; this.source = source; this.session = session; this.live = live;
    }

    static boolean asks(Play p) { return p.file == null && p.past == null && p.now() != null && p.now().service.speaks(); }

    // ---------------------------------------------------------------- the versions

    /** What the server can make of the first of its versions, to be shown and tried after the real ones. */
    static void lower(Play p) {
        if (p.versions.isEmpty() || p.kind == Item.LIVE) return;
        Play.Version from = null;
        for (Play.Version v : p.versions) if (from == null && v.service.speaks() && v.convert == 0) from = v;
        if (from == null) return;
        if (p.versions.size() == 1 && (from.label.equals("Version") || from.label.isEmpty())) from.label = "Original";
        for (int h : LOWER) {
            if (from.item.quality == 2 && h > 720 || from.item.quality == 1 && h > 480) continue;
            Play.Version v = new Play.Version();
            v.item = from.item; v.service = from.service; v.ext = from.ext; v.convert = h;
            v.label = "Converted, " + (h == 1080 ? "Full HD" : h + "p");
            p.versions.add(v);
        }
    }

    // ---------------------------------------------------------------- opening

    /** Asks the server. Off the screen's thread. */
    static Playing open(Tv tv, Play p, boolean small) throws IOException {
        Play.Version v = p.now();
        Play.Episode e = v.episode != null ? v.episode : p.episode();
        String id = e != null ? e.id : Jellyfin.film(v.service, v.item.xid), file = e != null ? "" : Jellyfin.file(v.service, v.item.xid);
        int most = v.convert > 0 ? v.convert : small ? 720 : tv.num("maxheight", 0);
        return open(v.service, id, file, p.live(), v.convert > 0, most);
    }

    /** Convert: in any case; most: the height nothing may be above, or 0. */
    static Playing open(TvDb.Service of, String id, String file, boolean live, boolean convert, int most) throws IOException {
        final TvDb.Service s = HomeFilms.as(of);
        JSONObject o = ask(s, id, file, live, convert, convert ? most : 0), m = pick(s, o, id, file);
        if (m == null) throw new Http.Refused(404, "");
        JSONObject v = Jellyfin.picture(m);
        if (!live && !convert && most > 0 && v != null && v.optInt("Height") > most * 1.1) { o = ask(s, id, file, false, true, most); JSONObject less = pick(s, o, id, file); if (less != null) m = less; }
        String made = m.isNull("TranscodingUrl") ? "" : m.optString("TranscodingUrl"), session = o.optString("PlaySessionId"), line = m.isNull("LiveStreamId") ? "" : m.optString("LiveStreamId"), source = m.optString("Id");
        boolean direct = made.isEmpty() || !convert && m.optBoolean("SupportsDirectPlay");
        if (made.isEmpty() && !m.optBoolean("SupportsDirectPlay") && !m.optBoolean("SupportsDirectStream")) throw new Http.Refused(404, "");       // nothing it could give us
        String url = !direct ? Keys.bare(whole(s, made)) : Jellyfin.base(s) + "/Videos/" + id + "/stream?static=true&mediaSourceId=" + Http.enc(source) + "&playSessionId=" + Http.enc(session) + "&deviceId=" + Keys.device
                + (line.isEmpty() ? "" : "&liveStreamId=" + Http.enc(line)) + (m.optString("ETag").isEmpty() ? "" : "&tag=" + Http.enc(m.optString("ETag")));
        Playing g = new Playing(s, HomeFilms.by(s, url), !direct, id, source, session, line);
        JSONArray l = m.optJSONArray("MediaStreams");
        for (int i = 0; l != null && i < l.length(); i++) {
            JSONObject t = l.optJSONObject(i);
            if (!"Subtitle".equals(t.optString("Type")) || !t.optBoolean("IsExternal") && (direct || !"External".equals(t.optString("DeliveryMethod")))) continue;
            String codec = t.optString("Codec").toLowerCase(Locale.ROOT), kind = codec.matches("ass|ssa") ? "ass" : codec.matches("vtt|webvtt") ? "vtt" : codec.matches("srt|subrip|mov_text|text|smi|sami") ? "srt" : null;
            if (kind == null) continue;                              // pictures of words can't come alone
            String at = "External".equals(t.optString("DeliveryMethod")) && !t.optString("DeliveryUrl").isEmpty() ? Keys.bare(whole(s, t.optString("DeliveryUrl"))) : Jellyfin.base(s) + "/Videos/" + id + "/" + source + "/Subtitles/" + t.optInt("Index") + "/0/Stream." + kind;
            String path = String.valueOf(Uri.parse(at).getPath()).toLowerCase(Locale.ROOT), lang = t.isNull("Language") ? "und" : t.optString("Language", "und");
            g.subtitles.add(new MediaItem.SubtitleConfiguration.Builder(Uri.parse(HomeFilms.by(s, at))).setMimeType(path.endsWith("vtt") ? MimeTypes.TEXT_VTT : path.matches(".*\\.(ass|ssa)") ? MimeTypes.TEXT_SSA : MimeTypes.APPLICATION_SUBRIP)
                    .setLanguage(lang).setLabel(t.isNull("Title") || t.optString("Title").isEmpty() ? null : t.optString("Title")).setRoleFlags(t.optBoolean("IsHearingImpaired") ? C.ROLE_FLAG_DESCRIBES_MUSIC_AND_SOUND : 0).setId("beside" + i).build());
        }
        return g;
    }

    private static String whole(TvDb.Service s, String path) { return path.matches("(?i)https?://.*") ? path : (path.startsWith("/media/") ? s.server : Jellyfin.base(s)) + (path.startsWith("/") ? "" : "/") + path; }

    private static JSONObject pick(TvDb.Service s, JSONObject o, String id, String file) {
        JSONArray l = o.optJSONArray("MediaSources");
        for (int i = 0; l != null && i < l.length(); i++) if (Jellyfin.brief(s, l.optJSONObject(i).optString("Id")).equals(file.isEmpty() ? id : file)) return l.optJSONObject(i);
        return l == null || l.length() == 0 || !file.isEmpty() ? null : l.optJSONObject(0);
    }

    private static JSONObject ask(TvDb.Service s, String id, String file, boolean live, boolean convert, int height) throws IOException {
        int bits = ALL;
        for (int i = 0; i < LOWER.length; i++) if (height > 0 && height <= LOWER[i]) bits = BITS[i];
        try {
            JSONObject b = new JSONObject().put("UserId", Jellyfin.me(s)).put("DeviceProfile", profile(convert ? height : 0, bits)).put("MaxStreamingBitrate", bits).put("AutoOpenLiveStream", live)
                    .put("EnableDirectPlay", !convert).put("EnableDirectStream", !convert || live).put("EnableTranscoding", true);
            if (!file.isEmpty()) b.put("MediaSourceId", file);
            return new JSONObject(Jellyfin.send(s, "POST", "/Items/" + id + "/PlaybackInfo?userId=" + Jellyfin.me(s), b));
        } catch (JSONException e) { throw new IOException("not an answer"); }
    }

    // ---------------------------------------------------------------- what this TV can do

    private static String[][] can;          // codec, widest picture
    /** The decoders of the TV for pictures. Sound is no question: what the TV can't do, the app brings along. */
    private static synchronized String[][] can() {
        if (can != null) return can;
        List<String[]> l = new ArrayList<>();
        String[][] names = {{"video/avc", "h264"}, {"video/hevc", "hevc"}, {"video/x-vnd.on2.vp8", "vp8"}, {"video/x-vnd.on2.vp9", "vp9"}, {"video/av01", "av1"}, {"video/mpeg2", "mpeg2video"}, {"video/mp4v-es", "mpeg4"}, {"video/3gpp", "h263"}, {"video/wvc1", "vc1"}};
        try {
            for (String[] n : names) {
                int wide = 0;
                for (MediaCodecInfo i : new MediaCodecList(MediaCodecList.REGULAR_CODECS).getCodecInfos()) if (!i.isEncoder()) for (String t : i.getSupportedTypes()) if (t.equalsIgnoreCase(n[0])) {
                    MediaCodecInfo.VideoCapabilities v = i.getCapabilitiesForType(t).getVideoCapabilities();
                    wide = Math.max(wide, v == null ? 1920 : v.getSupportedWidths().getUpper());
                }
                if (wide > 0) l.add(new String[]{n[1], "" + wide});
            }
        } catch (RuntimeException e) { Tv.log("decoders", e); }
        if (l.isEmpty()) for (String c : new String[]{"h264", "hevc", "mpeg4"}) l.add(new String[]{c, "3840"});      // it does not say; nearly all have these
        return can = l.toArray(new String[0][]);
    }

    static JSONObject profile(int height, int bits) throws JSONException {
        StringBuilder video = new StringBuilder();
        JSONArray limits = new JSONArray();
        for (String[] c : can()) {
            video.append(video.length() > 0 ? "," : "").append(c[0]);
            limits.put(new JSONObject().put("Type", "Video").put("Codec", c[0]).put("Conditions", new JSONArray().put(limit("Width", c[1]))));
        }
        limits.put(new JSONObject().put("Type", "Video").put("Codec", "h264").put("Conditions", new JSONArray().put(limit("VideoBitDepth", "8")).put(limit("Height", height > 0 ? "" + height : "2160"))));
        JSONObject direct = new JSONObject().put("Type", "Video").put("Container", "mkv,webm,mp4,m4v,mov,ts,mpegts,avi,flv,3gp,mpeg").put("VideoCodec", video.toString()).put("AudioCodec", "aac,mp3,mp2,ac3,eac3,dts,dca,truehd,mlp,flac,alac,opus,vorbis,amr_nb,amr_wb,pcm_s16le,pcm_s24le,pcm_mulaw,pcm_alaw");
        JSONObject made = new JSONObject().put("Type", "Video").put("Context", "Streaming").put("Protocol", "hls").put("Container", "ts").put("VideoCodec", "h264").put("AudioCodec", "aac,ac3,eac3,mp3").put("MaxAudioChannels", "6").put("MinSegments", 1).put("BreakOnNonKeyFrames", true);
        if (height > 0) made.put("Conditions", new JSONArray().put(limit("Height", "" + height)));
        JSONArray subs = new JSONArray();
        for (String f : new String[]{"srt", "subrip", "ass", "ssa", "vtt", "mov_text", "pgssub", "dvdsub", "dvbsub"}) subs.put(new JSONObject().put("Format", f).put("Method", "Embed"));
        for (String f : new String[]{"srt", "subrip", "vtt", "ass", "ssa"}) subs.put(new JSONObject().put("Format", f).put("Method", "External"));
        return new JSONObject().put("Name", "LectusPlay").put("MaxStreamingBitrate", bits).put("MaxStaticBitrate", ALL).put("DirectPlayProfiles", new JSONArray().put(direct)).put("TranscodingProfiles", new JSONArray().put(made))
                .put("ContainerProfiles", new JSONArray()).put("CodecProfiles", limits).put("SubtitleProfiles", subs);
    }
    private static JSONObject limit(String what, String most) throws JSONException { return new JSONObject().put("Condition", "LessThanEqual").put("Property", what).put("Value", most).put("IsRequired", false); }

    // ---------------------------------------------------------------- where the intro is

    /** The parts of an episode, and the chapters of what the server converts, are asked for once it opens. True when something came. */
    boolean parts(Play p, Play.Episode e, List<Parts.Chapter> chapters) throws IOException, JSONException {
        JSONObject o = Jellyfin.item(service, item);
        sheets = Sheets.of(service, item, source, o);
        chapters.addAll(Jellyfin.chapters(o));
        if (e == null || e.sent != null) return sheets != null || !chapters.isEmpty();
        JSONObject to = new JSONObject();
        Jellyfin.parts(service, item, o, to);
        if (to.length() > 0) e.sent = to;
        return to.length() > 0 || sheets != null || !chapters.isEmpty();
    }

    // ---------------------------------------------------------------- telling the server

    /** One after the other, so that the end never comes before the beginning. */
    private static final java.util.concurrent.ExecutorService line = java.util.concurrent.Executors.newSingleThreadExecutor();

    /** Now and then while it plays; the first time says that it began. */
    void at(Tv tv, long ms, boolean paused) {
        if (over || !(service.library() ? tv.seeing() == null : tv.marks.tells(service))) return;      // a library only hears what plays now
        boolean first = !told;
        told = true;
        say(first ? "/Sessions/Playing" : "/Sessions/Playing/Progress", ms, paused);
    }

    /** It is no longer open here. */
    void over(long ms) {
        if (over) return;
        over = true;
        if (told) say("/Sessions/Playing/Stopped", ms, false);
        if (converted) line.execute(() -> { try { Jellyfin.send(service, "DELETE", HomeFilms.by(service, "/Videos/ActiveEncodings?deviceId=" + Keys.device + "&playSessionId=" + Http.enc(session)), null); } catch (IOException e) { Tv.log("not told", e); } });
        if (!live.isEmpty() && !told) line.execute(() -> { try { Jellyfin.send(service, "POST", "/LiveStreams/Close?liveStreamId=" + Http.enc(live), null); } catch (IOException e) { Tv.log("not told", e); } });
    }

    private void say(String path, long ms, boolean paused) {
        line.execute(() -> {
            try {
                JSONObject o = new JSONObject().put("ItemId", item).put("MediaSourceId", source).put("PlaySessionId", session).put("PositionTicks", live.isEmpty() ? ms * 10000 : 0).put("IsPaused", paused).put("CanSeek", live.isEmpty()).put("PlayMethod", converted ? "Transcode" : "DirectPlay");
                if (!live.isEmpty()) o.put("LiveStreamId", live);
                Jellyfin.send(service, "POST", HomeFilms.by(service, path), o);
            } catch (IOException | JSONException e) { Tv.log("not told", e); }
        });
    }
}
