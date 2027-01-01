package dev.couch.browser;

import android.annotation.SuppressLint;
import android.app.Activity;
import android.graphics.Color;
import android.net.Uri;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import android.util.Log;
import android.view.Display;
import android.view.Gravity;
import android.view.SurfaceView;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowManager;
import android.widget.FrameLayout;

import androidx.annotation.NonNull;
import androidx.annotation.Nullable;
import androidx.media3.common.AudioAttributes;
import androidx.media3.common.C;
import androidx.media3.common.Format;
import androidx.media3.common.MediaItem;
import androidx.media3.common.MimeTypes;
import androidx.media3.common.PlaybackException;
import androidx.media3.common.PlaybackParameters;
import androidx.media3.common.Player;
import androidx.media3.common.TrackSelectionOverride;
import androidx.media3.common.TrackSelectionParameters;
import androidx.media3.common.Tracks;
import androidx.media3.common.VideoSize;
import androidx.media3.common.text.CueGroup;
import androidx.media3.common.util.UnstableApi;
import androidx.media3.datasource.DefaultDataSource;
import androidx.media3.datasource.HttpDataSource;
import androidx.media3.datasource.okhttp.OkHttpDataSource;
import androidx.media3.decoder.DecoderException;
import androidx.media3.exoplayer.DecoderCounters;
import androidx.media3.exoplayer.DefaultLoadControl;
import androidx.media3.exoplayer.DefaultRenderersFactory;
import androidx.media3.exoplayer.ExoPlaybackException;
import androidx.media3.exoplayer.ExoPlayer;
import androidx.media3.exoplayer.ForwardingRenderer;
import androidx.media3.exoplayer.Renderer;
import androidx.media3.exoplayer.audio.AudioSink;
import androidx.media3.exoplayer.audio.ForwardingAudioSink;
import androidx.media3.exoplayer.mediacodec.MediaCodecInfo;
import androidx.media3.exoplayer.mediacodec.MediaCodecSelector;
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory;
import androidx.media3.exoplayer.source.MediaSource;
import androidx.media3.exoplayer.source.ProgressiveMediaSource;
import androidx.media3.exoplayer.text.TextOutput;
import androidx.media3.extractor.DefaultExtractorsFactory;
import androidx.media3.extractor.ts.DefaultTsPayloadReaderFactory;
import androidx.media3.ui.AspectRatioFrameLayout;
import androidx.media3.ui.CaptionStyleCompat;
import androidx.media3.ui.SubtitleView;

import java.io.File;
import java.io.IOException;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

/** Plays one thing: picks the right source, recovers from trouble, and knows about live pause. The picture is in {@link #stage}. */
@UnstableApi
final class Engine implements Player.Listener, Meter.Owner {
    interface Host {
        void changed();
        /** Something the user should know: "picture", "screens", "format". */
        void trouble(String kind);
        void ended();
        /** The version just chosen does not open; the one before plays on. */
        default void back(Play.Version from) { }
        /** The first picture of what was asked for is on the screen. */
        default void picture() { }
    }

    interface Said { void on(String words); }

    static final String[] SHAPES = {"Fit", "Zoom", "Stretch", "16:9", "4:3"};

    private final Activity app;
    private final Tv tv;
    private final Handler main = new Handler(Looper.getMainLooper());
    final FrameLayout stage;
    private final AspectRatioFrameLayout frame;
    private final SurfaceView surface;
    final SubtitleView subtitles;
    /** Black over the last picture until the next one arrives. */
    private final View shut;
    Host host;
    ExoPlayer player;
    Play play;
    /** Named places in the file, once the player has read that far. */
    List<Parts.Chapter> chapters = Collections.emptyList();
    /** Small and silent extras, such as the other squares when watching several channels. */
    private final boolean simple;
    private LiveBuffer buffer;
    private long base;                      // where this piece starts: ms into the live buffer, or into an old programme
    private long place;                     // the same, as a byte in the buffer
    private long aim = -1;
    private int tries;
    private boolean playlist, wantPlaying = true, suspended;
    private volatile boolean started;
    private long resumeAt;
    private long size;                      // of a recording when it was opened; it may still be growing
    private int dropped;
    private Meter meter = new Meter();
    @Override public Meter meter() { return meter; }
    private int shownFrames, stuck;
    private long movedAt;
    private boolean soft;                   // this one plays with the software decoder, because the other one stopped
    private int stalls, cuts;               // times the picture had to wait, and times the connection was lost
    private long stalled, stalledFor, sought;
    private long line;                      // bits a second the connection gives when it is used
    private volatile long soundDelay, textDelay;       // microseconds
    private Format video, audio;
    private String videoDecoder = "", audioDecoder = "";
    private float speed = 1;
    private float ratio = 16 / 9f;
    String shape = "Fit";
    /** Whether sound is wanted; off for a preview while browsing sites. */
    private float volume = 1;

    Engine(Activity app, Tv tv, boolean simple) {
        this.app = app;
        this.tv = tv;
        before(tv);
        this.simple = simple;
        stage = new FrameLayout(app);
        stage.setBackgroundColor(Color.BLACK);
        frame = new AspectRatioFrameLayout(app);
        surface = new SurfaceView(app);
        frame.addView(surface, new FrameLayout.LayoutParams(-1, -1));
        stage.addView(frame, new FrameLayout.LayoutParams(-1, -1, Gravity.CENTER));
        shut = new View(app);
        shut.setBackgroundColor(Color.BLACK);
        stage.addView(shut, new FrameLayout.LayoutParams(-1, -1));
        subtitles = new SubtitleView(app);
        stage.addView(subtitles, new FrameLayout.LayoutParams(-1, -1));
        stage.setDescendantFocusability(ViewGroup.FOCUS_BLOCK_DESCENDANTS);
        stage.setFocusable(false);
        surface.setFocusable(false);
        soundDelay = tv.num("sounddelay", 0) * 1000L;
        shape = tv.set("shape", "Fit");
        styleSubtitles();
    }

    // ---------------------------------------------------------------- making the player

    /** Marked as this player's, so that all of it can be closed at once. */
    private OkHttpDataSource.Factory http() { return new OkHttpDataSource.Factory(r -> Http.call(r.newBuilder().tag(this).build(), 0)).setUserAgent(Http.agent); }

    private static DefaultExtractorsFactory extractors() {
        return new DefaultExtractorsFactory().setConstantBitrateSeekingEnabled(true)
                .setTsExtractorFlags(DefaultTsPayloadReaderFactory.FLAG_ALLOW_NON_IDR_KEYFRAMES | DefaultTsPayloadReaderFactory.FLAG_DETECT_ACCESS_UNITS);
    }

    private void build() {
        String decoder = soft ? "software" : tv.set("decoder", "auto");
        DefaultRenderersFactory f = new DefaultRenderersFactory(app) {
            @Override protected AudioSink buildAudioSink(@NonNull android.content.Context c, boolean floats, boolean params) {
                AudioSink s = super.buildAudioSink(c, floats, params);
                return s == null ? null : new ForwardingAudioSink(s) {
                    // Sound later is the same as picture earlier.
                    @Override public long getCurrentPositionUs(boolean ended) {
                        long t = super.getCurrentPositionUs(ended);
                        return t == CURRENT_POSITION_NOT_SET ? t : t + soundDelay;
                    }
                };
            }

            @Override protected void buildVideoRenderers(@NonNull android.content.Context c, int mode, @NonNull MediaCodecSelector m, boolean fallback, @NonNull android.os.Handler h, @NonNull androidx.media3.exoplayer.video.VideoRendererEventListener l, long joining, @NonNull ArrayList<Renderer> out) {
                super.buildVideoRenderers(c, mode, m, fallback, h, l, joining, out);
                for (int i = 0; i < out.size(); i++) if (out.get(i).getClass() == androidx.media3.exoplayer.video.MediaCodecVideoRenderer.class) out.set(i, new Pictures(c, m, joining, fallback, h, l));
            }

            @Override protected void buildTextRenderers(@NonNull android.content.Context c, @NonNull TextOutput o, @NonNull Looper l, int mode, @NonNull ArrayList<Renderer> out) {
                ArrayList<Renderer> made = new ArrayList<>();
                super.buildTextRenderers(c, o, l, mode, made);
                for (Renderer r : made) out.add(new ForwardingRenderer(r) {
                    @Override public void render(long position, long now) throws ExoPlaybackException { super.render(Math.max(0, position - textDelay), now); }
                });
            }
        };
        f.setEnableDecoderFallback(true);
        f.setExtensionRendererMode(decoder.equals("software") ? DefaultRenderersFactory.EXTENSION_RENDERER_MODE_PREFER : DefaultRenderersFactory.EXTENSION_RENDERER_MODE_ON);
        if (decoder.equals("software")) f.setMediaCodecSelector((mime, secure, tunnel) -> {
            List<MediaCodecInfo> all = MediaCodecSelector.DEFAULT.getDecoderInfos(mime, secure, tunnel), soft = new ArrayList<>();
            for (MediaCodecInfo i : all) if (i.softwareOnly) soft.add(i);
            return soft.isEmpty() ? all : soft;
        });
        int megabytes = simple ? 6 : tv.set("buffer", "normal").equals("large") ? 96 : 64;
        boolean slow = tv.set("buffer", "normal").equals("large");
        DefaultLoadControl load = new DefaultLoadControl.Builder().setTargetBufferBytes(megabytes << 20)
                .setBufferDurationsMs(simple ? 15000 : 120000, simple ? 20000 : 180000,       // steadily: a connection left idle for long is dropped by many services
                         slow ? 4000 : 900, slow ? 8000 : 2500).build();
        player = new ExoPlayer.Builder(app, f).setLoadControl(load).setSeekBackIncrementMs(10000).setSeekForwardIncrementMs(10000)
                .setAudioAttributes(new AudioAttributes.Builder().setUsage(C.USAGE_MEDIA).setContentType(C.AUDIO_CONTENT_TYPE_MOVIE).build(), !simple)
                .setHandleAudioBecomingNoisy(true).build();
        player.setVideoChangeFrameRateStrategy(C.VIDEO_CHANGE_FRAME_RATE_STRATEGY_OFF);
        player.addListener(this);
        player.addAnalyticsListener(new androidx.media3.exoplayer.analytics.AnalyticsListener() {
            @Override public void onDroppedVideoFrames(@NonNull EventTime t, int n, long ms) { dropped += n; }
            @Override public void onVideoDecoderInitialized(@NonNull EventTime t, @NonNull String name, long a, long b) { videoDecoder = name; }
            @Override public void onAudioDecoderInitialized(@NonNull EventTime t, @NonNull String name, long a, long b) { audioDecoder = name; }
            @Override public void onVideoInputFormatChanged(@NonNull EventTime t, @NonNull Format x, @Nullable androidx.media3.exoplayer.DecoderReuseEvaluation r) { video = x; matchRate(); }
            @Override public void onAudioInputFormatChanged(@NonNull EventTime t, @NonNull Format x, @Nullable androidx.media3.exoplayer.DecoderReuseEvaluation r) { audio = x; }
            @Override public void onBandwidthEstimate(@NonNull EventTime t, int ms, long bytes, long bits) { line = bits; }
            @Override public void onAudioDisabled(@NonNull EventTime t, @NonNull DecoderCounters c) { audio = null; }
        });
        player.setVideoSurfaceView(surface);
        sound();
        usual();
    }

    /** The user's usual languages and quality. What was picked for the last film does not carry over. */
    private void usual() {
        TrackSelectionParameters.Builder b = player.getTrackSelectionParameters().buildUpon().clearOverrides();
        String a = tv.set("audiolang", ""), s = play != null && play.subtitleFile != null ? "und" : tv.set("sublang", "off");
        b.setPreferredAudioLanguage(a.isEmpty() ? null : a);
        b.setTrackTypeDisabled(C.TRACK_TYPE_TEXT, simple || s.equals("off"));
        b.setPreferredTextLanguage(s.equals("off") ? null : s);
        if (simple) b.setMaxVideoSize(1280, 720);
        else if (tv.num("maxheight", 0) > 0) b.setMaxVideoSize(Integer.MAX_VALUE, tv.num("maxheight", 0));
        player.setTrackSelectionParameters(b.build());
    }

    /** Dolby Vision from a disc also holds a picture in HDR10. Where the TV has no decoder for all of it, that one is shown. */
    private static final class Pictures extends androidx.media3.exoplayer.video.MediaCodecVideoRenderer {
        Pictures(android.content.Context c, MediaCodecSelector m, long joining, boolean fallback, android.os.Handler h, androidx.media3.exoplayer.video.VideoRendererEventListener l) { super(c, m, joining, fallback, h, l, 50); }
        @NonNull @Override protected List<MediaCodecInfo> getDecoderInfos(@NonNull MediaCodecSelector m, @NonNull Format f, boolean secure) throws androidx.media3.exoplayer.mediacodec.MediaCodecUtil.DecoderQueryException {
            List<MediaCodecInfo> l = super.getDecoderInfos(m, f, secure);
            return l.isEmpty() && MimeTypes.VIDEO_DOLBY_VISION.equals(f.sampleMimeType) && f.codecs != null && f.codecs.matches("dv(he|h1)\\.07.*") ? m.getDecoderInfos(MimeTypes.VIDEO_H265, secure, false) : l;
        }
    }

    // ---------------------------------------------------------------- playing

    void play(Play p, long fromMs) {
        stop();
        play = p;
        gain = p.item == null ? 0 : p.item.gain;
        sound();
        playlist = false;
        chapters = Collections.emptyList();
        tries = 0;
        speed = 1;
        textDelay = 0;
        started = false;
        over();
        dropped = stalls = cuts = stuck = 0;
        movedAt = 0;
        if (soft && player != null) { player.release(); player = null; }
        soft = false;
        screens = "";
        askedScreens = Net.now() - 14000;                         // first a few seconds in, when the one before is no longer counted
        stalled = stalledFor = 0;
        sought = Net.now();
        looking = null;
        looked = -60000;
        meter = new Meter();
        quiet = false;
        wantPlaying = true;
        shut.setVisibility(View.VISIBLE);
        if (player != null) usual();
        open(fromMs);
    }

    boolean showing(Item t) { return play != null && play.item != null && t != null && play.live() && play.item.contains(t); }
    boolean active() { return play != null; }

    /** Opens the current thing at a place, making a new connection. */
    private void open(long ms) {
        main.removeCallbacks(again);
        tell(ms);
        if (player == null) build();
        video = audio = null;
        suspended = false;
        closeBuffer();
        Http.drop(this);
        base = 0;
        resumeAt = ms;
        way = play.now() == null ? null : Ways.now(play.now().service);
        if (Playing.asks(play)) { ask(ms); return; }
        open(ms, play.url(play.past != null ? ms / 1000 : 0, playlist));
    }

    // ---- the user's own server says how it wants this opened, and hears how it goes

    private Playing told;
    Playing told() { return told; }
    Sheets sheets() { return told == null ? null : told.sheets; }
    TvDb.Service from() { return told == null ? null : told.service; }
    private Object asking;
    private void ask(long ms) {
        final Play mine = play;
        final Object me = asking = new Object();
        final Play.Episode e = play.episode();
        tv.atOnce(() -> Playing.open(tv, mine, simple), (p, why) -> {
            if (play != mine || asking != me || player == null) { if (p != null) p.over(0); return; }
            asking = null;
            if (p == null) { bad(null, why instanceof Http.Refused ? ((Http.Refused) why).code : 0, false); return; }
            told = p;
            open(ms, p.url);
            if (simple || play.live()) return;
            final List<Parts.Chapter> l = new ArrayList<>();
            tv.ask(() -> p.parts(mine, e, l), (any, no) -> { if (told == p && any != null && any) { chapters = l.isEmpty() ? new ArrayList<>(chapters) : l; if (host != null) host.changed(); } });
        });
    }
    private final Runnable telling = new Runnable() {
        @Override public void run() { main.removeCallbacks(this); if (told == null || !started || simple) return; told.at(tv, position(), paused()); main.postDelayed(this, 10000); }
    };
    private void tell(long at) { asking = null; if (told != null) told.over(at); told = null; }

    private void open(long ms, String url) {
        if (url == null || url.isEmpty()) { trouble("picture"); return; }
        MediaItem.Builder m = new MediaItem.Builder().setUri(url);
        String path = String.valueOf(Uri.parse(url).getPath()).toLowerCase(java.util.Locale.ROOT);
        if (path.endsWith(".m3u8") || url.contains("m3u8")) m.setMimeType(MimeTypes.APPLICATION_M3U8);
        else if (path.endsWith(".mpd")) m.setMimeType(MimeTypes.APPLICATION_MPD);
        else if (play.live() && !simple) { ring(url); return; }
        size = play.file == null ? 0 : play.file.length();
        if (play.past != null) base = play.now().service.portal() ? 0 : play.now().service.panel() ? ms / 60000 * 60000 : ms;      // a portal gives the whole programme
        List<MediaItem.SubtitleConfiguration> beside = told != null ? new ArrayList<>(told.subtitles) : play.now() != null ? HomeFilms.subtitles(play.now().service, url) : new ArrayList<>();
        if (play.subtitleFile != null) beside.add(new MediaItem.SubtitleConfiguration.Builder(Uri.fromFile(new File(play.subtitleFile)))
                .setMimeType(MimeTypes.APPLICATION_SUBRIP).setLanguage("und").setLabel("Downloaded").setSelectionFlags(C.SELECTION_FLAG_DEFAULT).setId("downloaded").build());
        m.setSubtitleConfigurations(beside);
        DefaultMediaSourceFactory f = new DefaultMediaSourceFactory(reading(new DefaultDataSource.Factory(app, http()), url), extractors()).setLoadErrorHandlingPolicy(patience());
        start(f.createMediaSource(m.build()), play.live() || ms - base <= 0 ? C.TIME_UNSET : ms - base);
    }

    /** Lets the chapters be picked out of what the player reads anyway. */
    private androidx.media3.datasource.DataSource.Factory reading(androidx.media3.datasource.DataSource.Factory f, String url) {
        if (play.live() || play.past != null || play.file != null || simple) return f;
        final Play mine = play;
        final int version = play.version;
        final Parts.Reader r = new Parts.Reader(l -> main.post(() -> { if (play == mine && play.version == version) { chapters = l; if (host != null) host.changed(); } }));
        return () -> {
            final androidx.media3.datasource.DataSource in = f.createDataSource();
            return new androidx.media3.datasource.DataSource() {
                private long at;
                @Override public void addTransferListener(@NonNull androidx.media3.datasource.TransferListener l) { in.addTransferListener(l); }
                @Override public long open(@NonNull androidx.media3.datasource.DataSpec s) throws IOException { at = s.uri.toString().equals(url) ? s.position : -1; return in.open(s); }
                @Override public int read(@NonNull byte[] b, int off, int len) throws IOException {
                    int n = in.read(b, off, len);
                    if (n > 0 && at >= 0) { r.feed(at, b, off, n); at += n; }
                    return n;
                }
                @Override public Uri getUri() { return in.getUri(); }
                @Override public java.util.Map<String, List<String>> getResponseHeaders() { return in.getResponseHeaders(); }
                @Override public void close() throws IOException { in.close(); }
            };
        };
    }

    /** With other addresses to try, a film that has not begun does not wait for this one again. One that plays has a while in hand: the address changes behind it, and it reads on there. */
    private androidx.media3.exoplayer.upstream.DefaultLoadErrorHandlingPolicy patience() {
        final Play.Version v = play.now();
        if (v == null || play.file != null || !Ways.many(v.service)) return new androidx.media3.exoplayer.upstream.DefaultLoadErrorHandlingPolicy(2);
        final Play mine = play;
        return new androidx.media3.exoplayer.upstream.DefaultLoadErrorHandlingPolicy(8) {
            @Override public long getRetryDelayMsFor(@NonNull LoadErrorInfo e) {
                if (!started) return C.TIME_UNSET;
                main.post(() -> { if (play == mine) { String tried = way; tv.atOnce(() -> tv.sync.find(v.service, tried), (r, why) -> { if (play == mine) way = Ways.now(v.service); }); } });
                return super.getRetryDelayMsFor(e);
            }
        };
    }

    private void start(MediaSource s, long at) {
        if (at == C.TIME_UNSET) player.setMediaSource(s); else player.setMediaSource(s, at);
        player.setPlaybackParameters(new PlaybackParameters(speed));
        player.setPlayWhenReady(wantPlaying);
        player.prepare();
        if (Log.isLoggable("Couch", Log.DEBUG)) Log.d("Couch", "opening " + play.title);
    }

    /** Live television goes through the buffer, so it can be paused. */
    private void ring(String url) {
        boolean keep = tv.on("rewind", true);
        File dir = new File(app.getCacheDir(), "live");
        long room = Math.min(600L << 20, app.getCacheDir().getUsableSpace() / 3);
        final LiveBuffer[] mine = new LiveBuffer[1];
        LiveBuffer.Listener l = new LiveBuffer.Listener() {
            @Override public void other(boolean list) { main.post(() -> { if (buffer == mine[0] && list) direct(url, true); else if (buffer == mine[0]) direct(url, false); }); }
            @Override public void down(int code, int n) { main.post(() -> { if (buffer == mine[0]) lost(code, n); }); }
            @Override public void up() { main.post(() -> { if (buffer != mine[0]) return; over(); if (host != null) host.changed(); }); }
        };
        try {
            buffer = keep && room > 60 << 20 ? new LiveBuffer(url, dir, room, l) : new LiveBuffer(url, null, 12 << 20, l);
        } catch (IOException e) {
            try { buffer = new LiveBuffer(url, null, 12 << 20, l); } catch (IOException never) { return; }
        }
        mine[0] = buffer;
        buffer.meter = meter;
        buffer.start();
        from(0, 0);
    }

    private void direct(String url, boolean list) {
        closeBuffer();
        MediaItem.Builder m = new MediaItem.Builder().setUri(url);
        if (list) m.setMimeType(MimeTypes.APPLICATION_M3U8);
        start(new DefaultMediaSourceFactory(new DefaultDataSource.Factory(app, http()), extractors()).createMediaSource(m.build()), C.TIME_UNSET);
    }

    /** Plays the buffer from a moment in it. */
    private void from(long time, long at) {
        base = time;
        place = at;
        sought = Net.now();
        final LiveBuffer b = buffer;
        start(new ProgressiveMediaSource.Factory(() -> b.new Source(at), extractors()).createMediaSource(new MediaItem.Builder().setUri("live://buffer/" + at).build()), C.TIME_UNSET);
    }

    private void lost(int code, int n) {
        if (n == 1 && started) cuts++;
        if (code < 400 && n == 1) leave();
        if (started && code < 400 && n == 1 && !Net.recent()) return;      // a short gap; what is in the buffer covers it
        if (elsewhere(() -> { })) return;
        if (n == 2 && told != null) { open(0); return; }           // the server closed this channel; it has to open it anew
        if (passing(code)) { hold(code); return; }
        if (n == 2 && !playlist && play.now() != null && play.now().service.panel() && !(play.now().url != null && play.now().url.startsWith("http"))) { playlist = true; open(0); return; }
        if (n >= 2) failed(code);
    }

    private void closeBuffer() {
        if (buffer == null) return;
        buffer.close();
        if (!buffer.refused()) leave();
        buffer = null;
    }

    void stop() {
        tell(position());
        looking = null;
        quiet = false;
        main.removeCallbacksAndMessages(null);
        gone();
        closeBuffer();
        Http.drop(this);
        if (player != null) { player.stop(); player.clearMediaItems(); }
        play = null;
        over();
        subtitles.setCues(null);
        rate(0);
    }

    void release() {
        stop();
        if (player != null) player.release();
        player = null;
        sound();
        if (stage.getParent() != null) ((ViewGroup) stage.getParent()).removeView(stage);
    }

    /** The app went to the background: let go of the decoder and the connection, remember the place. */
    void suspend() {
        if (play == null || player == null) return;
        long at = play.live() ? 0 : position();
        tell(at);
        looking = null;
        main.removeCallbacksAndMessages(null);
        gone();
        closeBuffer();
        Http.drop(this);
        over();
        player.release();
        player = null;
        sound();
        resumeAt = at;
        suspended = true;
    }

    void wake() { quiet = false; if (suspended && play != null) open(resumeAt); }

    /** The TV takes no sound, most likely because it is switched off. The connection is let go, and it goes on by itself once sound gets out again. */
    boolean quiet;
    static java.util.function.BooleanSupplier sounds = Sound::moves;
    private void listen(PlaybackException e) {
        final Play mine = play;
        tv.ask(() -> sounds.getAsBoolean(), (out, why) -> {
            if (play != mine || quiet && !suspended) return;
            if (out == null || out) { if (quiet) wake(); else failed(e); return; }
            if (!quiet) {
                Tv.log("no sound gets out, waiting for the TV", null);
                suspend();
                if (!suspended) return;
                quiet = true;
                if (host != null) host.changed();
            }
            main.postDelayed(() -> { if (play == mine && quiet) listen(e); }, 4000);
        });
    }

    // ---------------------------------------------------------------- where we are

    /** In a film: ms from its start. Live: ms in the buffer. */
    long position() {
        if (player == null) return resumeAt;
        if (aim >= 0) return aim;
        if (play != null && !play.live() && !started) return Math.max(resumeAt, player.getCurrentPosition());
        return base + Math.max(0, player.getCurrentPosition());
    }

    long length() {
        if (play == null) return 0;
        if (play.past != null) return play.past.stop - play.past.start;
        if (buffer != null) return buffer.newest();
        long d = player == null ? C.TIME_UNSET : player.getDuration();
        return d == C.TIME_UNSET || d < 0 ? 0 : d;
    }

    /** How far behind the live picture, in ms. */
    long behind() {
        if (play == null || !play.live() || player == null) return 0;
        if (buffer != null) return Math.max(0, Math.min(room(), buffer.newest() - position()));
        long o = player.getCurrentLiveOffset();
        return o == C.TIME_UNSET ? Math.max(0, length() - position()) : o;
    }

    /** How far back live television can be wound from the newest moment. */
    long room() {
        if (buffer != null) return Math.max(0, buffer.newest() - buffer.oldest());
        return player != null && player.isCurrentMediaItemSeekable() ? length() : 0;
    }

    void seek(long ms) {
        if (play == null || player == null) return;
        if (buffer != null) {
            long[] m = buffer.find(Math.max(buffer.oldest(), Math.min(ms, buffer.newest() - 3000)));
            from(m[0], m[1]);
            return;
        }
        if (play.live()) { player.seekTo(Math.max(0, Math.min(ms, length()))); return; }
        long to = Math.max(0, length() > 0 ? Math.min(ms, length() - 1000) : ms);
        if (play.past != null && !player.isCurrentMediaItemSeekable()) {
            long at = position(), m = to / 60000 * 60000;                      // the service only starts on whole minutes
            if (play.now().service.panel() && to > at && m <= at) to = Math.min(m + 60000, length());
            if (to < length()) open(to);
            return;
        }
        if (play.past != null) { player.seekTo(Math.max(0, to - base)); return; }
        started = true;
        sought = Net.now();
        player.seekTo(to);
    }

    void goLive() { if (buffer != null) seek(buffer.newest()); else if (player != null) player.seekToDefaultPosition(); }

    boolean paused() { return !wantPlaying; }

    void pause(boolean on) {
        wantPlaying = !on;
        if (player == null) return;
        if (told != null) telling.run();
        player.setPlayWhenReady(!on);
        // Resuming after the buffer went round: carry on from the oldest moment that is left.
        if (!on && buffer != null && position() < buffer.oldest()) seek(buffer.oldest() + 2000);
    }

    /** It has a picture, or stands at one. */
    boolean ready() { return player != null && play != null && started && !gaveUp && player.getPlaybackState() != Player.STATE_IDLE; }
    boolean ended() { return player != null && player.getPlaybackState() == Player.STATE_ENDED; }
    boolean waiting() { return player != null && player.getPlaybackState() == Player.STATE_BUFFERING; }

    // ---------------------------------------------------------------- what the player says

    @Override public void onPlaybackStateChanged(int s) {
        if (play == null || player == null) return;
        if (s == Player.STATE_BUFFERING && started && stalled == 0 && Net.now() - sought > 1500) { stalled = Net.now(); stalls++; }
        else if (s != Player.STATE_BUFFERING && stalled > 0) { stalledFor += Net.now() - stalled; stalled = 0; }
        if (s == Player.STATE_READY) { tries = 0; started = true; if (buffer == null) over(); if (told != null) telling.run(); }
        if (s == Player.STATE_ENDED) {
            if (buffer != null) {
                long[] m = buffer.after(place);
                if (m != null) from(m[0], m[1]); else again(2000);
                return;
            }
            if (play.live()) { again(1000); return; }
            if (play.recording != null && (Recorder.busy(play.recording.id) || play.file.length() > size + (1 << 20))) { again(3000); return; }
            if (host != null) host.ended();
        }
        if (host != null) host.changed();
    }

    @Override public void onIsPlayingChanged(boolean on) { if (Log.isLoggable("Couch", Log.DEBUG)) Log.d("Couch", "playing " + on); if (host != null) host.changed(); }
    @Override public void onTracksChanged(@NonNull Tracks t) {
        // Without a decoder for the picture only the sound would play. The server can make another picture of it.
        if (!simple && told != null && !told.converted && play != null && !play.live() && t.containsType(C.TRACK_TYPE_VIDEO) && !t.isTypeSupported(C.TRACK_TYPE_VIDEO, true) && Decoders.of().sure && otherVersion()) return;
        if (host != null) host.changed();
    }
    @Override public void onCues(@NonNull CueGroup g) { subtitles.setCues(g.cues); }

    @Override public void onRenderedFirstFrame() { shut.setVisibility(View.GONE); if (host != null) host.picture(); }

    /** Whether there is a picture of what was asked for. */
    boolean pictured() { return play != null && shut.getVisibility() != View.VISIBLE; }

    /** A very small copy of what is on the screen, for the light it casts. Nothing comes where the TV does not allow it. */
    void look(java.util.function.Consumer<android.graphics.Bitmap> to) {
        android.view.Surface here = surface.getHolder().getSurface();
        if (!pictured() || here == null || !here.isValid()) return;
        android.graphics.Bitmap b = android.graphics.Bitmap.createBitmap(96, 54, android.graphics.Bitmap.Config.ARGB_8888);
        try { android.view.PixelCopy.request(surface, b, r -> { if (r == android.view.PixelCopy.SUCCESS && pictured()) to.accept(b); }, main); } catch (RuntimeException e) { /* the picture has just gone */ }
    }

    @Override public void onVideoSizeChanged(@NonNull VideoSize v) {
        if (v.width == 0 || v.height == 0) return;
        ratio = v.width * v.pixelWidthHeightRatio / v.height;
        shape(shape);
        if (host != null) host.changed();
    }

    private final Runnable again = () -> { if (play != null) open(play.live() ? 0 : position()); };
    private void again(long ms) { main.removeCallbacks(again); next = Net.now() + ms; main.postDelayed(again, ms); }

    // ---------------------------------------------------------------- another address of the same service

    private String way;                     // the address in use when this was opened
    private Object looking;
    private long looked = -60000;

    /** Something did not come. With several addresses for the login it is first seen whether another one works; what else can be done waits for that. */
    private boolean elsewhere(Runnable no) {
        if (looking != null) return true;
        Play.Version v = play.now();
        if (v == null || play.file != null || !Ways.many(v.service) || !Net.online || Net.now() - looked < 5000) return false;
        final Object me = looking = new Object();
        looked = Net.now();
        final String tried = way;
        final long at = play.live() ? 0 : position();
        tv.atOnce(() -> tv.sync.find(v.service, tried), (r, why) -> {
            if (looking != me) return;
            looking = null;
            if (r != null && r == Ways.MOVED) {
                tries = 0;
                over();
                playlist = false;
                way = Ways.now(v.service);
                if (buffer != null && started) buffer.hurry(); else open(at);
            } else no.run();
            if (host != null) host.changed();
        });
        if (host != null) host.changed();
        return true;
    }

    // ---------------------------------------------------------------- trouble that passes by itself

    /** When a connection to a service was last closed, by any player. A service can take a while to notice. */
    private static long left = Net.now();
    private static long noted;

    /** The moment is kept, because the service goes on counting when the TV restarts or the app is closed in the middle of a film. */
    private void leave() {
        left = Net.now();
        noted = left;
        tv.prefs.edit().putLong("streamed", System.currentTimeMillis()).apply();
    }

    /** While a stream is open, now and then: a TV that goes dark tells nobody. */
    void mark() { if (play != null && play.file == null && held == 0 && started && Net.now() - noted > 20000) leave(); }

    /** What is known from before the app was started. */
    private static void before(Tv tv) {
        if (noted != 0) return;
        noted = 1;
        long ago = System.currentTimeMillis() - tv.prefs.getLong("streamed", 0);
        if (ago >= 60000 && ago < Net.KEPT) left = Net.now() - ago;
    }

    private long held, limit, next;         // waiting quietly since, for at most, and when the next try comes
    private int asked, free, times;
    private boolean full, gaveUp, crowd;

    private void gone() { if (play != null && play.file == null && buffer == null && held == 0 && !gaveUp) leave(); }
    private void over() { held = 0; asked = free = times = 0; full = gaveUp = false; }

    /** No internet, a network that just changed, or a service that still counts the connection from before: no reason for an error yet. */
    private boolean passing(int code) {
        if (gaveUp || play == null || play.file != null || code == 404 || code == 410 || code >= 400 && Playing.asks(play)) return false;
        long now = Net.now();
        if (held > 0) {
            if (!Net.online || now - held < limit || Net.crowded(code) && now - left < Net.KEPT) return true;
            over();
            gaveUp = true;
            return false;
        }
        if (!Net.recent() && (simple || now - left > Net.lasts(code) || !Net.refused(code) && !(started && code == 0))) return false;
        held = now;
        limit = Net.recent() ? Net.SOON : 60000;
        full = Net.refused(code);
        return true;
    }

    private void hold(int code) {
        crowd = Net.crowded(code);
        if (buffer == null) { resumeAt = play.live() ? 0 : position(); again(Net.online ? Net.pause(++times) * 1000L : 10000); }
        if (Log.isLoggable("Couch", Log.DEBUG)) Log.d("Couch", "hold: answer " + code + ", " + note(false));
        if (host != null) host.changed();
        main.removeCallbacks(count);
        main.postDelayed(count, 1000);
        Play.Version v = play.now();
        if (!Net.refused(code)) { full = false; return; }
        if (asked == 0) full = true;
        if (v == null || !v.service.panel() || asked++ > 2 && asked % 3 != 0) return;
        // Is it really about the number of screens?
        final Play mine = play;
        tv.ask(() -> login(v), (s, why) -> {
            if (play != mine || held == 0) return;
            if (expired(why)) { giveUp("expired"); return; }
            int busy = s == null ? -1 : Net.busy(s.used, s.screens);
            if (busy >= 0) full = busy == 1;
            if (busy == 0 && ++free > 3) giveUp("picture");
        });
    }

    private void giveUp(String kind) { over(); gaveUp = true; main.removeCallbacks(again); trouble(kind); }

    /** Counts the seconds on the screen. */
    private final Runnable count = new Runnable() {
        @Override public void run() { if (held == 0) return; if (host != null) host.changed(); main.postDelayed(this, 1000); }
    };

    /** One line about what is being waited for, or null. */
    String note(boolean ok) {
        if (looking != null && play != null) return "Trying your other addresses";
        if (held == 0 || play == null) return null;
        if (!Net.online) return "Waiting for the internet";
        if (!full) return "Reconnecting";
        long at = buffer != null ? buffer.next() : next, s = (at - Net.now() + 999) / 1000;
        long free = crowd ? (left + Net.FREE - Net.now() + 999) / 1000 : 0;
        if (free > 0) return "Your service still counts your last connection, for " + String.format(java.util.Locale.ROOT, "%d:%02d", free / 60, free % 60) + " at most";
        return "Your service still counts your last connection. " + (s > 0 ? "Trying again in " + s + " s" + (ok ? ", or press OK" : "") : "Trying again");
    }

    /** The viewer does not want to wait for the next try. False when nothing is being waited for. */
    boolean hurry() {
        if (held == 0) return false;
        if (buffer != null) buffer.hurry(); else if (next > Net.now()) again(0);
        return true;
    }

    /** The network is another one now, and what was open went with the old one; or it was found to work after all. */
    void net(boolean moved) {
        if (play == null || player == null || play.file != null) return;
        if (!moved || !Net.online) { if (!moved) hurry(); return; }
        boolean idle = player.getPlaybackState() == Player.STATE_IDLE;
        long at = play.live() ? 0 : position();
        over();
        tries = 0;
        if (buffer != null) { if (buffer.began() < Net.changed()) { held = Net.now(); limit = Net.SOON; main.removeCallbacks(count); main.post(count); } buffer.hurry(); if (host != null) host.changed(); return; }
        // A film plays on from what it has and fetches the rest anew by itself. The others can't go on in the middle.
        if (idle || play.live() || play.past != null) open(at);
    }

    private TvDb.Service login(Play.Version v) throws Sync.Problem {
        TvDb.Service s = new TvDb.Service();
        s.server = v.service.server; s.user = v.service.user; s.pass = v.service.pass;
        tv.sync.login(s);
        return s;
    }

    private static boolean expired(Exception why) { return why instanceof Sync.Problem && ((Sync.Problem) why).kind.equals("expired"); }

    @Override public void onPlayerError(@NonNull PlaybackException e) {
        if (play == null) return;
        if (Log.isLoggable("Couch", Log.DEBUG)) Log.d("Couch", "player: " + e.getErrorCodeName(), e);
        if (e.errorCode == PlaybackException.ERROR_CODE_BEHIND_LIVE_WINDOW) { player.seekToDefaultPosition(); player.prepare(); return; }
        for (Throwable t = e; t != null; t = t.getCause()) if (String.valueOf(t.getMessage()).contains("stuck playing with no progress")) { listen(e); return; }
        failed(e);
    }

    private void failed(PlaybackException e) {
        if (buffer != null) {
            // The buffer reports a lost connection itself. Anything else: pick up again from what is there.
            String m = String.valueOf(e.getCause() == null ? "" : e.getCause().getMessage());
            if (m.contains("too old")) { seek(buffer.oldest() + 2000); return; }
            if (++tries < 4) { long t = position(); main.postDelayed(() -> { if (buffer != null) seek(t); }, 500); return; }
            closeBuffer();
        }
        int code = 0;
        for (Throwable t = e; t != null; t = t.getCause()) if (t instanceof HttpDataSource.InvalidResponseCodeException) code = ((HttpDataSource.InvalidResponseCodeException) t).responseCode;
        final int got = code;
        final boolean cannot = e.errorCode >= 3000 && e.errorCode < 5000;     // the file or the decoder, not the connection
        // An address that was given up can answer with a page, which looks like a strange film.
        if ((!cannot || !started) && elsewhere(() -> bad(e, got, cannot))) return;
        bad(e, code, cannot);
    }

    private void bad(PlaybackException e, int code, boolean cannot) {
        if (started && held == 0) leave();
        if (!cannot && passing(code)) { hold(code); return; }
        tries++;
        if (play.past != null && !play.pastOther && !started) { play.pastOther = true; open(resumeAt); return; }
        if (cannot && tries >= 2 || code == 404 || code == 410) {
            if (play.live() && !playlist && play.now() != null && play.now().service.panel()) { playlist = true; open(0); return; }
            if (otherVersion()) return;
            if (cannot && !(play.live() && e.errorCode == PlaybackException.ERROR_CODE_PARSING_CONTAINER_UNSUPPORTED)) { trouble("format"); return; }      // an empty answer is no picture, not a strange one
        }
        if (tries <= 3 && !Net.crowded(code) && code != 403 && code != 401 && code != 404 && code != 410) { resumeAt = play.live() ? 0 : position(); again(1000L * tries * tries); return; }
        failed(code);
    }

    private boolean otherVersion() {
        Play.Version from = play.now();
        boolean back = play.back >= 0 && play.back < play.versions.size();
        if (!back && play.version + 1 >= play.versions.size()) return false;
        long at = play.live() ? 0 : position();
        if (back) { play.version = play.chosen = play.back; play.back = -1; if (host != null) host.back(from); } else play.version++;
        play.fit.stuck |= back && from.convert > 0;
        play.fit.broken |= from.convert == 0 && play.now().convert > 0;
        play.fit.now = play.now().convert;
        chapters = Collections.emptyList();
        playlist = false;
        tries = 0;
        open(at);
        return true;
    }

    private void failed(int code) {
        if (!Net.refused(code) && otherVersion()) return;
        Play.Version v = play.now();
        if (v == null || !v.service.panel() || code == 404) { trouble("picture"); return; }
        // Ask the service whether every screen it allows is taken.
        final Play mine = play;
        tv.ask(() -> login(v), (s, why) -> {
            if (play != mine) return;
            trouble(expired(why) ? "expired" : s != null && s.screens > 0 && s.used >= s.screens ? "screens" : "picture");
        });
    }

    private void trouble(String kind) {
        if (host != null) host.trouble(kind);
        if (kind.equals("picture") && play.live() && buffer == null) again(10000);
    }

    void retry() { tries = 0; looking = null; looked = -60000; over(); if (play != null) { play.version = Math.min(play.chosen, play.versions.size() - 1); if (play.now() != null) play.fit.now = play.now().convert; playlist = false; open(play.live() ? 0 : position()); } }

    void version(int i) {
        long at = play.live() ? 0 : position();
        play.back = play.version == i ? -1 : play.version;
        play.version = play.chosen = i;
        playlist = false;
        chapters = Collections.emptyList();
        tries = 0;
        looking = null;
        over();
        open(at);
    }

    // ---------------------------------------------------------------- choices

    static final class Track { String label, detail; boolean on; androidx.media3.common.TrackGroup group; int index; }

    List<Track> tracks(int type) {
        List<Track> l = new ArrayList<>();
        if (player == null) return l;
        for (Tracks.Group g : player.getCurrentTracks().getGroups()) {
            if (g.getType() != type) continue;
            for (int i = 0; i < g.length; i++) {
                if (type != C.TRACK_TYPE_VIDEO && !g.isTrackSupported(i, true)) continue;
                Format f = g.getTrackFormat(i);
                Track t = new Track();
                t.group = g.getMediaTrackGroup();
                t.index = i;
                t.on = g.isTrackSelected(i);
                String lang = f.language == null || f.language.equals("und") ? "" : new java.util.Locale(f.language).getDisplayLanguage(java.util.Locale.ENGLISH);
                if (type == C.TRACK_TYPE_VIDEO) {
                    t.label = f.height > 0 ? f.height + "p" : "Picture " + (i + 1);
                    t.detail = f.bitrate > 0 ? mbps(f.bitrate) : "";
                } else {
                    t.label = f.label != null && !f.label.isEmpty() ? lang.isEmpty() || f.label.contains(lang) ? f.label : lang + ", " + f.label : lang.isEmpty() ? (type == C.TRACK_TYPE_AUDIO ? "Sound " : "Subtitles ") + (l.size() + 1) : lang;
                    t.detail = type == C.TRACK_TYPE_AUDIO ? channels(f.channelCount) : (f.roleFlags & C.ROLE_FLAG_DESCRIBES_MUSIC_AND_SOUND) != 0 ? "For hard of hearing" : "";
                }
                l.add(t);
            }
        }
        return l;
    }

    static String channels(int n) { return n == 1 ? "Mono" : n == 2 ? "Stereo" : n == 6 ? "5.1" : n == 8 ? "7.1" : ""; }
    static String mbps(long bits) { return String.format(java.util.Locale.US, "%.1f Mbps", bits / 1e6); }

    /** Null turns subtitles off, or goes back to automatic for sound and picture. */
    void choose(int type, Track t) {
        if (player == null) return;
        TrackSelectionParameters.Builder b = player.getTrackSelectionParameters().buildUpon().clearOverridesOfType(type);
        b.setTrackTypeDisabled(type, type == C.TRACK_TYPE_TEXT && t == null);
        if (t != null) b.setOverrideForType(new TrackSelectionOverride(t.group, t.index));
        player.setTrackSelectionParameters(b.build());
        String lang = t == null ? null : t.group.getFormat(t.index).language;
        if (type == C.TRACK_TYPE_TEXT) tv.keep("sublang", t == null ? "off" : lang == null ? "und" : lang);
        if (type == C.TRACK_TYPE_AUDIO && lang != null) tv.keep("audiolang", lang);
        if (type == C.TRACK_TYPE_TEXT && t == null) subtitles.setCues(null);
    }

    /** Subtitles saved in a file, shown from now on. */
    /** Pictures in a second, times 1000, or 0 when the film does not say. */
    int fps() { Format v = video; return v == null || v.frameRate <= 0 ? 0 : Math.round(v.frameRate * 1000); }

    void addSubtitles(String file) {
        long at = position();
        play.subtitleFile = file;
        if (player == null) return;                                   // in the background; it opens with them later
        TrackSelectionParameters.Builder b = player.getTrackSelectionParameters().buildUpon().clearOverridesOfType(C.TRACK_TYPE_TEXT);
        b.setTrackTypeDisabled(C.TRACK_TYPE_TEXT, false).setPreferredTextLanguage("und");
        player.setTrackSelectionParameters(b.build());
        open(at);
    }

    int textDelay() { return (int) (textDelay / 1000); }
    void textDelay(int ms) { textDelay = ms * 1000L; }
    int soundDelay() { return (int) (soundDelay / 1000); }
    void soundDelay(int ms) {
        soundDelay = ms * 1000L;
        tv.keep("sounddelay", ms);
        if (player != null && buffer == null && player.isCurrentMediaItemSeekable()) player.seekTo(player.getCurrentPosition());
    }

    float speed() { return speed; }
    void speed(float s) { speed = s; if (player != null) player.setPlaybackParameters(new PlaybackParameters(s)); }
    void volume(float v) { volume = v; sound(); }

    /** Louder than it comes, in decibels, as somebody said of this channel. A player only goes down by itself, so Android's own effect does the rest. */
    private int gain;
    private android.media.audiofx.LoudnessEnhancer louder;
    private int louderFor;
    void lift(Item t, int db) { if (play != null && t.is(play.item)) { gain = db; sound(); } }
    private void sound() {
        if (player != null) player.setVolume(volume * (gain < 0 ? (float) Math.pow(10, gain / 20.0) : 1));
        int id = player == null ? C.AUDIO_SESSION_ID_UNSET : player.getAudioSessionId();
        if (louder != null && (id != louderFor || gain <= 0)) { louder.release(); louder = null; }
        if (gain <= 0 || id == C.AUDIO_SESSION_ID_UNSET) return;
        try {
            if (louder == null) { louder = new android.media.audiofx.LoudnessEnhancer(id); louderFor = id; }
            louder.setTargetGain(gain * 100);
            louder.setEnabled(true);
        } catch (RuntimeException e) { louder = null; }             // not every device has it
    }
    @Override public void onAudioSessionIdChanged(int id) { sound(); }

    void shape(String s) {
        shape = s;
        frame.setAspectRatio(s.equals("16:9") ? 16 / 9f : s.equals("4:3") ? 4 / 3f : ratio);
        frame.setResizeMode(s.equals("Zoom") ? AspectRatioFrameLayout.RESIZE_MODE_ZOOM : s.equals("Stretch") ? AspectRatioFrameLayout.RESIZE_MODE_FILL : AspectRatioFrameLayout.RESIZE_MODE_FIT);
    }

    static final String[] COLORS = {"White", "Yellow", "Green", "Blue"}, SIZES = {"Small", "Medium", "Large", "Largest"}, BACKS = {"Outline", "Box", "Shadow"};

    @SuppressLint("WrongConstant") void styleSubtitles() {
        String c = tv.set("subcolor", "White"), b = tv.set("subback", "Box"), s = tv.set("subsize", "Medium");
        int color = c.equals("Yellow") ? 0xFFFFE45C : c.equals("Green") ? 0xFF9BE88A : c.equals("Blue") ? 0xFF9CD3FF : Color.WHITE;
        subtitles.setApplyEmbeddedStyles(false);
        subtitles.setApplyEmbeddedFontSizes(false);
        subtitles.setStyle(new CaptionStyleCompat(color, b.equals("Box") ? 0xB3000000 : 0, 0, b.equals("Outline") ? CaptionStyleCompat.EDGE_TYPE_OUTLINE : b.equals("Shadow") ? CaptionStyleCompat.EDGE_TYPE_DROP_SHADOW : CaptionStyleCompat.EDGE_TYPE_NONE,
                Color.BLACK, android.graphics.Typeface.createFromAsset(app.getAssets(), "fonts/600.ttf")));
        subtitles.setFractionalTextSize(s.equals("Small") ? 0.042f : s.equals("Large") ? 0.066f : s.equals("Largest") ? 0.084f : 0.053f);
        subtitles.setBottomPaddingFraction(tv.set("subplace", "Low").equals("High") ? 0.16f : 0.07f);
    }

    /** Subtitles move up while the controls cover the bottom of the picture. */
    void lift(float part) { subtitles.setTranslationY(-stage.getHeight() * part); }

    // ---------------------------------------------------------------- frame rate

    private void matchRate() {
        if (simple || !tv.on("matchrate", false) || video == null || video.frameRate <= 0) return;
        rate(video.frameRate);
    }

    /** Asks the TV for a refresh rate the film divides into evenly. 0 gives the usual one back. */
    private void rate(float fps) {
        if (simple || Build.VERSION.SDK_INT < 23) return;
        WindowManager.LayoutParams p = app.getWindow().getAttributes();
        int want = 0;
        if (fps > 0) {
            Display d = app.getWindowManager().getDefaultDisplay();
            Display.Mode now = d.getMode();
            float best = Float.MAX_VALUE;
            for (Display.Mode m : d.getSupportedModes()) {
                if (m.getPhysicalWidth() != now.getPhysicalWidth() || m.getPhysicalHeight() != now.getPhysicalHeight()) continue;
                float times = m.getRefreshRate() / fps, off = Math.abs(times - Math.round(times));
                if (Math.round(times) < 1 || off > 0.01f) continue;
                if (times < best) { best = times; want = m.getModeId(); }
            }
        }
        if (p.preferredDisplayModeId == want) return;
        p.preferredDisplayModeId = want;
        app.getWindow().setAttributes(p);
    }

    // ---------------------------------------------------------------- details, recording

    /** Seconds of picture that are here already. */
    long ahead() { return player == null ? 0 : Math.max(player.getTotalBufferedDuration(), buffer != null ? behind() : 0); }

    /** How far a film is loaded, as a place in it. */
    long loaded() { return player == null ? 0 : position() + player.getTotalBufferedDuration(); }

    /** Bits a second the picture itself takes, or 0 while that is not known. */
    long needs() {
        if (video != null && video.bitrate > 0) return video.bitrate + (audio != null && audio.bitrate > 0 ? audio.bitrate : 0);
        if (buffer != null) return meter.age(Net.now()) > 25000 ? meter.rate(20000, Net.now()) : 0;
        long len = length();
        return play == null || play.past != null || play.live() || len <= 0 || meter.size < 4 << 20 ? 0 : meter.size * 8000 / len;
    }

    private String screens = "";
    private boolean many;
    private long askedScreens;

    /** Asks the service now and then how many screens it counts, while somebody is looking. */
    private void countScreens() {
        Play.Version v = play.now();
        if (v == null || !v.service.panel() || Net.now() - askedScreens < 20000) return;
        askedScreens = Net.now();
        final Play mine = play;
        tv.ask(() -> login(v), (s, why) -> { if (play == mine && s != null) { screens = s.screens > 0 ? s.used + " of " + s.screens + " in use" : s.used + " in use"; many = s.screens > 0 && s.used > s.screens; } });
    }

    /** Closes everything this app has open except what is playing, then says what the service still counts. Other devices are out of reach. */
    void only(Said said) {
        for (TvDb.Todo t : Recorder.running()) if (play == null || !t.key.equals(play.key)) Recorder.cancel(app, tv, t);
        Http.dropOthers(this, buffer);
        if (held > 0 || waiting()) retry();
        final Play mine = play;
        Play.Version v = play == null ? null : play.now();
        if (v == null || !v.service.panel()) { said.on("Only this one is open now"); return; }
        main.postDelayed(() -> tv.ask(() -> login(v), (s, why) -> {
            if (play != mine) return;
            askedScreens = 0;
            said.on(s == null || s.used <= 1 ? "Only this one is open now" : "Closed here. Your service still counts " + s.used + ": another device, or an old connection");
        }), 2000);
    }

    /** Some decoders stop giving pictures while the sound goes on. Then it is opened anew, and the second time with the software decoder. */
    void watchPicture() {
        DecoderCounters c = player == null || play == null || !started || soft || simple || !player.isPlaying() || video == null ? null : player.getVideoDecoderCounters();
        if (c == null || Net.now() - sought < 3000) { movedAt = 0; return; }
        c.ensureUpdated();
        if (movedAt == 0 || c.renderedOutputBufferCount != shownFrames) { shownFrames = c.renderedOutputBufferCount; movedAt = Net.now(); return; }
        if (Net.now() - movedAt < 4000) return;
        long at = play.live() ? 0 : position();
        stuck++;
        Tv.log("the picture stopped, " + videoDecoder + ", " + stuck, null);
        movedAt = 0;
        sought = Net.now();
        if (stuck > 1) {
            if (video.height > 1088) return;                       // too much for the processor
            soft = true;
            player.release();
            player = null;
        }
        open(at);
    }

    /** Automatic: the picture gets smaller when the line asks for it, and larger again. True when it just did. */
    boolean fit() {
        if (simple || told == null || play == null || play.live() || play.file != null || player == null || paused() || held > 0 || looking != null || !told.makes || !play.sizes()) return false;
        long now = Net.now();
        int was = play.fit.now, to = play.fit.look(now, waiting(), !started || now - sought < 1500, enough() ? 0 : meter.rate(5000, now), line, ahead(), told.high, told.bits);
        if (to == was) return false;
        Tv.log("the picture goes from " + was + " to " + to + ", " + mbps(line()), null);
        size(to);                                                  // should it not open, the one before plays on
        return true;
    }

    /** What plays now, made in this height by the server; 0 for as it is. The sound and the subtitles stay in the languages they are in. */
    void size(int high) {
        int n = play.sized(high);
        if (n < 0) return;
        if (player != null) {
            TrackSelectionParameters.Builder b = player.getTrackSelectionParameters().buildUpon();
            for (Tracks.Group g : player.getCurrentTracks().getGroups()) for (int i = 0; i < g.length; i++) {
                if (!g.isTrackSelected(i)) continue;
                Format f = g.getTrackFormat(i);
                if (g.getType() == C.TRACK_TYPE_AUDIO) b.setPreferredAudioLanguage(f.language);
                if (g.getType() == C.TRACK_TYPE_TEXT) b.setPreferredTextLanguage(f.language == null ? "und" : f.language).setPreferredTextRoleFlags(f.roleFlags);
            }
            if (told != null && !told.converted) play.sound = nth();
            player.setTrackSelectionParameters(b.clearOverrides().build());
        }
        List<Parts.Chapter> had = chapters;
        version(n);
        chapters = had;
        sought = Net.now();
    }

    /** Which of the film's sounds is heard, or -1. */
    private int nth() {
        int n = 0;
        for (Tracks.Group g : player.getCurrentTracks().getGroups()) if (g.getType() == C.TRACK_TYPE_AUDIO) { if (g.isSelected()) return n; n++; }
        return -1;
    }

    /** Another sound of a film that the server converts: it has to put that one in. */
    void sound(int n) {
        String lang = told == null || n >= told.sounds.size() ? "" : told.sounds.get(n)[2];
        play.sound = n;
        if (!lang.isEmpty()) tv.keep("audiolang", lang);
        size(play.now().convert);
    }

    /** What the connection gives, in bits a second, or 0 while that is not known. */
    long line() {
        long now = Net.now();
        if (waiting() || tight()) return now - sought < 4000 || meter.age(now) < 4000 ? line : meter.rate(4000, now);      // just opened: too little has come to tell
        return Math.max(line, meter.best());
    }

    /** What the line gives when it is known to be too slow, else 0. */
    long slow() { return play != null && play.fit.slow(waiting() || tight()) ? line() : 0; }

    /** Why the server converts what plays, or null when it does not. */
    String why() {
        if (told == null || !told.converted || play == null || play.live()) return null;
        return Fit.why(play.fit, told.reasons, told.service.library() || play.now().service.library() ? "Home" : "your server", play.episode() != null ? "episode" : "movie");
    }

    /** Nothing more is asked for, because there is plenty. */
    private boolean enough() { return buffer == null && player != null && !player.isLoading() && player.getTotalBufferedDuration() > 5000; }

    /** The speed is too low for the picture and little is left. */
    boolean tight() { return play != null && play.file == null && player != null && !enough() && meter.age(Net.now()) > 4000
            && (waiting() || buffer == null && needs() > 0 && ahead() < 6000 && meter.rate(3000, Net.now()) < needs()); }

    /** Above the end of the line: speed and what was downloaded. What is ready shows on the line itself. Null when it does not come over the network. */
    String flow() {
        if (play == null || player == null || play.file != null) return null;
        long r = meter.rate(3000, Net.now());
        return (r == 0 && enough() ? "All loaded for now" : mbps(r)) + "   " + Meter.megabytes(meter.total());
    }

    private static String[] row(String a, String b, boolean warn) { return warn ? new String[]{a, b, ""} : new String[]{a, b}; }

    float[] speeds() { return meter.seconds(60, Net.now()); }

    /** The network side: enough to tell a slow service from a slow Wi-Fi or a VPN. */
    List<String[]> network() {
        List<String[]> l = new ArrayList<>();
        if (player == null || play == null) return l;
        if (play.file != null) { l.add(row("Source", "A recording on this TV", false)); return l; }
        long now = Net.now(), needs = needs();
        l.add(row("Speed", enough() && meter.rate(3000, now) == 0 ? "Enough loaded, best " + mbps(meter.best()) : mbps(meter.rate(3000, now)) + ", best " + mbps(meter.best()), tight()));
        if (needs > 0) l.add(row("Needs", mbps(needs), false));
        l.add(row("Ahead", ahead() / 1000 + " s", tight()));
        l.add(row("Downloaded", Meter.megabytes(meter.total()) + (play.live() || play.past != null || meter.size <= 4 << 20 ? "" : " of " + Meter.megabytes(meter.size)), false));
        l.add(row("Server", (meter.host.isEmpty() ? "No answer yet" : meter.host + ", " + meter.took + " ms") + (meter.code >= 400 ? ", error " + meter.code : "") + (meter.failed.isEmpty() ? "" : ", " + meter.failed), meter.code >= 400 || !meter.failed.isEmpty()));
        l.add(row("Network", Net.path(app), !Net.online));
        countScreens();
        if (!screens.isEmpty()) l.add(row("Screens", screens, many));
        long wait = stalledFor + (stalled > 0 ? now - stalled : 0);
        l.add(row("Stops", stalls + (stalls == 0 ? "" : ", " + (wait + 500) / 1000 + " s in all") + (cuts == 0 ? "" : ", connection lost " + cuts + (cuts == 1 ? " time" : " times")), stalled > 0));
        return l;
    }

    /** The picture side. */
    List<String[]> details() {
        List<String[]> l = new ArrayList<>();
        if (player == null) return l;
        if (video != null) {
            l.add(new String[]{"Picture", video.width + " x " + video.height + (video.frameRate > 0 ? ", " + Math.round(video.frameRate) + " fps" : "")});
            l.add(new String[]{"Video", codec(video.sampleMimeType) + ", " + (videoDecoder.contains("android") || videoDecoder.contains("google") ? "software" : "hardware")});
        }
        if (audio != null) l.add(new String[]{"Sound", codec(audio.sampleMimeType) + (channels(audio.channelCount).isEmpty() ? "" : ", " + channels(audio.channelCount))});
        if (buffer != null) l.add(new String[]{"Wind back", Tv.minutes((int) (room() / 1000))});
        DecoderCounters c = player.getVideoDecoderCounters();
        if (c != null) { c.ensureUpdated(); l.add(new String[]{"Frames", c.renderedOutputBufferCount + " shown"}); }
        l.add(row("Dropped", dropped + " frames", dropped > 50));
        return l;
    }

    private static String codec(String m) {
        if (m == null) return "Unknown";
        switch (m) {
            case MimeTypes.VIDEO_H264: return "H.264";
            case MimeTypes.VIDEO_H265: return "H.265";
            case MimeTypes.VIDEO_MPEG2: return "MPEG-2";
            case MimeTypes.AUDIO_AAC: return "AAC";
            case MimeTypes.AUDIO_AC3: return "Dolby Digital";
            case MimeTypes.AUDIO_E_AC3: return "Dolby Digital Plus";
            case MimeTypes.AUDIO_MPEG: return "MP3";
            case MimeTypes.AUDIO_MPEG_L2: return "MP2";
            default: return m.substring(m.indexOf('/') + 1).toUpperCase(java.util.Locale.ROOT);
        }
    }

    /** The buffer of the channel on screen, so a recording needs no second connection. */
    LiveBuffer buffer() { return buffer; }
}
