package dev.couch.browser;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.media.MediaMetadata;
import android.media.session.MediaSession;
import android.media.session.PlaybackState;
import android.os.Build;
import android.os.IBinder;

import androidx.media3.common.AudioAttributes;
import androidx.media3.common.C;
import androidx.media3.common.MediaItem;
import androidx.media3.common.PlaybackException;
import androidx.media3.common.Player;
import androidx.media3.datasource.okhttp.OkHttpDataSource;
import androidx.media3.exoplayer.ExoPlayer;
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory;

import org.json.JSONException;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

/** Plays songs and audiobooks from LectusPlay Home. It goes on while somebody looks around, also outside the app. */
@androidx.media3.common.util.UnstableApi
final class Music {
    interface Heard { void music(); }
    private static final int AHEAD = 12;

    private final Tv tv;
    private final List<Heard> ears = new ArrayList<>();
    private ExoPlayer player;
    private MediaSession session;
    final List<Yours.Thing> queue = new ArrayList<>();
    private List<Yours.Thing> order = new ArrayList<>();
    /** Which one plays; the first of them that the player has, and how many. */
    int at = -1;
    private int first, has, turn;
    boolean shuffled, loads;
    /** 0 no, 1 all of them, 2 this one. */
    int repeat;
    /** A book: all of the queue is one thing. */
    Yours.Thing book;
    String trouble = "", from = "";
    private final Runnable tick = this::tick;
    private int ticks;

    Music(Tv tv) { this.tv = tv; }

    void hear(Heard h, boolean on) { ears.remove(h); if (on) ears.add(h); }
    private void changed() { for (Heard h : new ArrayList<>(ears)) h.music(); tell(); }

    boolean active() { return at >= 0 && at < queue.size(); }
    boolean plays() { return player != null && player.getPlayWhenReady() && active() && trouble.isEmpty(); }
    Yours.Thing now() { return active() ? queue.get(at) : null; }

    // ---------------------------------------------------------------- what plays

    void play(List<Yours.Thing> l, int i, String from) { start(l, i, 0, from, null); }
    void mix(List<Yours.Thing> l, String from) { List<Yours.Thing> m = new ArrayList<>(l); Collections.shuffle(m); start(m, 0, 0, from, null); shuffled = true; order = new ArrayList<>(l); }
    /** A book goes on at a place in the whole of it. */
    void read(Yours.Thing b, long ms) {
        List<Yours.Thing> l = b.parts();
        int i = 0;
        while (i + 1 < l.size() && ms >= l.get(i).ms()) ms -= l.get(i++).ms();
        start(l, i, ms, b.name, b);
    }
    private void start(List<Yours.Thing> l, int i, long ms, String from, Yours.Thing book) {
        if (l.isEmpty()) return;
        over(true);
        queue.clear();
        queue.addAll(l);
        order = new ArrayList<>(l);
        shuffled = false;
        this.from = from;
        this.book = book;
        MainActivity a = MainActivity.showing;
        if (a != null) a.hideVideo();
        fill(i, ms, true);
    }

    private ExoPlayer player() {
        if (player != null) return player;
        player = new ExoPlayer.Builder(tv.c).setMediaSourceFactory(new DefaultMediaSourceFactory(new OkHttpDataSource.Factory(r -> Http.call(r.newBuilder().tag(this).build(), 0))))
            .setAudioAttributes(new AudioAttributes.Builder().setUsage(C.USAGE_MEDIA).setContentType(C.AUDIO_CONTENT_TYPE_MUSIC).build(), true).setHandleAudioBecomingNoisy(true).setWakeMode(C.WAKE_MODE_NETWORK).build();
        player.addListener(new Player.Listener() {
            @Override public void onMediaItemTransition(MediaItem m, int why) {
                if (m == null || loads) return;
                int i = first + player.getCurrentMediaItemIndex();
                if (i == at && why != Player.MEDIA_ITEM_TRANSITION_REASON_REPEAT) return;
                at = i;
                gain();
                more();
                changed();
            }
            @Override public void onPlaybackStateChanged(int s) { if (s == Player.STATE_ENDED && !loads) ended(); changed(); }
            @Override public void onPlayWhenReadyChanged(boolean on, int why) { changed(); service(); }
            @Override public void onPlayerError(PlaybackException e) { Tv.log("sound", e); trouble = Net.shut(tv.c) ? Home.VPN : "This does not play"; changed(); }
        });
        return player;
    }

    /** Gives the player this one and some that follow, so that there is no gap between them. */
    private void fill(int i, long ms, boolean on) {
        final int mine = ++turn;
        final List<Yours.Thing> l = new ArrayList<>(queue.subList(i, Math.min(queue.size(), i + AHEAD)));
        at = i; loads = true; trouble = "";
        player().stop();
        player.clearMediaItems();
        player.setPlayWhenReady(on);
        changed();
        tv.atOnce(() -> tv.yours.tickets(l), (u, why) -> {
            if (mine != turn || player == null) return;
            loads = false;
            if (u == null) { Tv.log("tickets", why); trouble = Home.says(why); changed(); return; }
            first = i; has = u.size();
            List<MediaItem> m = new ArrayList<>();
            for (String s : u) m.add(MediaItem.fromUri(s));
            player.setMediaItems(m, 0, ms);
            player.setRepeatMode(repeat == 2 ? Player.REPEAT_MODE_ONE : Player.REPEAT_MODE_OFF);
            gain();
            player.prepare();
            changed();
            tv.main.removeCallbacks(tick);
            tv.main.postDelayed(tick, 1000);
        });
    }
    private void more() {
        final int mine = turn, next = first + has;
        if (at < next - 3 || next >= queue.size()) return;
        final List<Yours.Thing> l = new ArrayList<>(queue.subList(next, Math.min(queue.size(), next + AHEAD)));
        has += l.size();
        tv.calmly(() -> tv.yours.tickets(l), (u, why) -> {
            if (mine != turn || player == null) return;
            if (u == null) { has -= l.size(); return; }
            for (String s : u) player.addMediaItem(MediaItem.fromUri(s));
        });
    }
    /** As loud as the others: only ever softer, as nothing here keeps a louder one from breaking. */
    private void gain() {
        Yours.Thing t = now();
        if (t == null || player == null) return;
        double g = t.o.optDouble(order.size() > 1 && !shuffled && t.type.equals("Audio") && t.o.has("AlbumNormalizationGain") ? "AlbumNormalizationGain" : "NormalizationGain", 0);
        player.setVolume((float) Math.min(1, Math.pow(10, g / 20)));
    }

    private void ended() {
        if (at + 1 < queue.size()) { fill(at + 1, 0, true); return; }
        if (repeat == 1 && book == null) { fill(0, 0, true); return; }
        over(true);
        if (player != null) player.setPlayWhenReady(false);
        if (book != null) { stop(); return; }
        fill(0, 0, false);
    }

    // ---------------------------------------------------------------- the keys

    void toggle() { if (!active()) return; if (!trouble.isEmpty()) { fill(at, position(), true); return; } player().setPlayWhenReady(!player.getPlayWhenReady()); over(false); }
    void pause() { if (player != null && player.getPlayWhenReady()) { player.setPlayWhenReady(false); over(false); } }
    void next() { if (at + 1 < queue.size()) go(at + 1); else if (repeat == 1) go(0); }
    void previous() { if (book == null && player != null && player.getCurrentPosition() > 4000 || at <= 0) seek(0); else go(at - 1); }
    void go(int i) { if (i < 0 || i >= queue.size()) return; over(false); if (player != null && !loads && i >= first && i < first + player.getMediaItemCount() && trouble.isEmpty()) { player.seekTo(i - first, 0); player.setPlayWhenReady(true); } else fill(i, 0, true); }
    private long before() { long n = 0; if (book != null) for (int i = 0; i < at; i++) n += queue.get(i).ms(); return n; }
    /** In the song, or in the whole of a book. */
    long position() { return before() + (player == null || loads ? 0 : player.getCurrentPosition()); }
    long length() { if (book != null) return book.ms(); long d = player == null ? C.TIME_UNSET : player.getDuration(); return d == C.TIME_UNSET || d <= 0 ? now() == null ? 0 : now().ms() : d; }
    void seek(long ms) {
        if (!active() || player == null) return;
        ms = Math.max(0, Math.min(ms, Math.max(0, length() - 1000)));
        if (book != null) {
            int i = 0;
            while (i + 1 < queue.size() && ms >= queue.get(i).ms()) ms -= queue.get(i++).ms();
            if (i != at) { fill(i, ms, player.getPlayWhenReady()); return; }
        }
        player.seekTo(ms);
        changed();
    }
    void speed(float f) { player().setPlaybackSpeed(f); changed(); }
    float speed() { return player == null ? 1 : player.getPlaybackParameters().speed; }
    void repeat(int r) { repeat = r; if (player != null) player.setRepeatMode(r == 2 ? Player.REPEAT_MODE_ONE : Player.REPEAT_MODE_OFF); changed(); }
    void shuffle() {
        Yours.Thing t = now();
        if (t == null || book != null) return;
        List<Yours.Thing> rest = new ArrayList<>(order);
        int i = 0;
        if (shuffled) i = Math.max(0, rest.indexOf(t)); else { rest.remove(t); Collections.shuffle(rest); rest.add(0, t); }
        shuffled = !shuffled;
        queue.clear(); queue.addAll(rest);
        again(i);
    }
    void after(List<Yours.Thing> l, boolean last) {
        if (!active() || book != null) { play(l, 0, l.size() == 1 ? l.get(0).name : "Your queue"); return; }
        queue.addAll(last ? queue.size() : at + 1, l);
        order.addAll(l);
        again(at);
    }
    void drop(int i) { if (i == at || i < 0 || i >= queue.size()) return; order.remove(queue.remove(i)); again(i < at ? at - 1 : at); }
    /** The queue is another one now: what plays goes on, and what follows is asked for anew. */
    private void again(int i) {
        at = i;
        if (player == null || loads) { fill(i, 0, true); return; }
        turn++;
        int c = player.getCurrentMediaItemIndex(), n = player.getMediaItemCount();
        if (c + 1 < n) player.removeMediaItems(c + 1, n);
        if (c > 0) player.removeMediaItems(0, c);
        first = i; has = 1;
        more();
        changed();
    }

    void stop() {
        if (player == null) return;
        over(true);
        turn++;
        player.release();
        player = null;
        queue.clear();
        at = -1; loads = false; trouble = ""; book = null;
        tv.main.removeCallbacks(tick);
        if (session != null) { session.release(); session = null; }
        service();
        changed();
    }

    // ---------------------------------------------------------------- what Home hears of it

    private void tick() {
        if (!active()) return;
        if (plays() && ++ticks % 10 == 0) over(false);
        tv.main.postDelayed(tick, 1000);
    }
    private void over(boolean end) {
        Yours.Thing t = now();
        if (t == null || player == null || loads || player.getCurrentPosition() < 1000) return;
        final JSONObject o;
        try {
            o = new JSONObject().put("ItemId", t.id).put("PositionTicks", player.getCurrentPosition() * 10000).put("IsPaused", !player.getPlayWhenReady()).put("PlayMethod", "DirectPlay");
            if (!t.file.isEmpty()) o.put("MediaSourceId", t.file);
        } catch (JSONException e) { throw new IllegalStateException(e); }
        if (tv.seeing() == null) tv.calmly(() -> tv.yours.tell("POST", "/Sessions/Playing/" + (end ? "Stopped" : "Progress"), o), (r, why) -> { });
    }

    // ---------------------------------------------------------------- what Android hears of it

    private void tell() {
        Yours.Thing t = now();
        if (t == null) return;
        if (session == null) {
            session = new MediaSession(tv.c, "LectusPlay");
            session.setCallback(new MediaSession.Callback() {
                @Override public void onPlay() { if (!plays()) toggle(); }
                @Override public void onPause() { pause(); }
                @Override public void onSkipToNext() { next(); }
                @Override public void onSkipToPrevious() { previous(); }
                @Override public void onSeekTo(long ms) { seek(ms); }
                @Override public void onStop() { stop(); }
            });
            session.setActive(true);
        }
        session.setMetadata(new MediaMetadata.Builder().putString(MediaMetadata.METADATA_KEY_TITLE, t.name).putString(MediaMetadata.METADATA_KEY_ARTIST, t.maker()).putString(MediaMetadata.METADATA_KEY_ALBUM, t.text("Album")).putLong(MediaMetadata.METADATA_KEY_DURATION, length()).build());
        session.setPlaybackState(new PlaybackState.Builder().setActions(PlaybackState.ACTION_PLAY | PlaybackState.ACTION_PAUSE | PlaybackState.ACTION_PLAY_PAUSE | PlaybackState.ACTION_SKIP_TO_NEXT | PlaybackState.ACTION_SKIP_TO_PREVIOUS | PlaybackState.ACTION_SEEK_TO | PlaybackState.ACTION_STOP)
            .setState(loads ? PlaybackState.STATE_BUFFERING : plays() ? PlaybackState.STATE_PLAYING : PlaybackState.STATE_PAUSED, position(), plays() ? speed() : 0).build());
    }

    private void service() {
        Intent i = new Intent(tv.c, Room.class);
        try { if (plays()) { if (Build.VERSION.SDK_INT >= 26) tv.c.startForegroundService(i); else tv.c.startService(i); } else tv.c.stopService(i); } catch (RuntimeException e) { Tv.log("sound, without its service", e); }
    }

    /** Only there so that Android lets the music go on. */
    public static final class Room extends Service {
        @Override public IBinder onBind(Intent i) { return null; }
        @Override public int onStartCommand(Intent i, int flags, int id) {
            Notification.Builder b;
            if (Build.VERSION.SDK_INT >= 26) {
                ((NotificationManager) getSystemService(NOTIFICATION_SERVICE)).createNotificationChannel(new NotificationChannel("sound", "Music", NotificationManager.IMPORTANCE_LOW));
                b = new Notification.Builder(this, "sound");
            } else b = new Notification.Builder(this);
            Yours.Thing t = Tv.get(this).music.now();
            Notification n = b.setSmallIcon(R.drawable.ic_music).setContentTitle(t == null ? "LectusPlay" : t.name).setContentText(t == null ? "" : t.maker()).setOngoing(true)
                .setContentIntent(PendingIntent.getActivity(this, 9, new Intent(this, MainActivity.class), PendingIntent.FLAG_IMMUTABLE)).build();
            if (Build.VERSION.SDK_INT >= 29) startForeground(9, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK); else startForeground(9, n);
            return START_NOT_STICKY;
        }
        @Override public void onTaskRemoved(Intent i) { Tv.get(this).music.stop(); stopSelf(); }
    }
}
