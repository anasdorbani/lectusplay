package dev.couch.browser;

import android.content.Intent;
import android.media.MediaMetadata;
import android.media.session.MediaSession;
import android.media.session.PlaybackState;
import android.view.KeyEvent;

/**
 * The buttons of headphones while a film or a channel plays. Those of the remote come to the window; Android sends those of a headset
 * only to an app that says it plays something. Here they become the same keys, so they do what the remote does. Music has its own (Music.java).
 */
final class Headset {
    interface Keys { boolean key(KeyEvent e); }

    final MediaSession session;
    final MediaSession.Callback buttons;
    private String said = "";

    Headset(android.content.Context c, Keys keys) {
        session = new MediaSession(c, "LectusPlay film");
        session.setCallback(buttons = new MediaSession.Callback() {
            @Override public boolean onMediaButtonEvent(Intent i) {
                KeyEvent e = i.getParcelableExtra(Intent.EXTRA_KEY_EVENT);
                if (e == null) return false;
                // The one button on a cable.
                return keys.key(e.getKeyCode() == KeyEvent.KEYCODE_HEADSETHOOK ? new KeyEvent(e.getDownTime(), e.getEventTime(), e.getAction(), KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE, e.getRepeatCount()) : e);
            }
            // What is asked for without a key, such as by Alexa.
            @Override public void onPlay() { press(KeyEvent.KEYCODE_MEDIA_PLAY); }
            @Override public void onPause() { press(KeyEvent.KEYCODE_MEDIA_PAUSE); }
            @Override public void onStop() { press(KeyEvent.KEYCODE_MEDIA_STOP); }
            @Override public void onSkipToNext() { press(KeyEvent.KEYCODE_MEDIA_NEXT); }
            @Override public void onSkipToPrevious() { press(KeyEvent.KEYCODE_MEDIA_PREVIOUS); }
            @Override public void onFastForward() { press(KeyEvent.KEYCODE_MEDIA_FAST_FORWARD); }
            @Override public void onRewind() { press(KeyEvent.KEYCODE_MEDIA_REWIND); }
            private void press(int k) { keys.key(new KeyEvent(KeyEvent.ACTION_DOWN, k)); keys.key(new KeyEvent(KeyEvent.ACTION_UP, k)); }
        }, new android.os.Handler(android.os.Looper.getMainLooper()));
    }

    /** Android counts on by itself, so it is told only what is new. */
    void tell(String title, String sub, boolean live, boolean paused, boolean waits, long at, long length) {
        String now = title + "\n" + sub + "\n" + length / 1000 + live;
        if (!now.equals(said)) {
            MediaMetadata.Builder b = new MediaMetadata.Builder().putString(MediaMetadata.METADATA_KEY_TITLE, title).putString(MediaMetadata.METADATA_KEY_ARTIST, sub);
            if (!live && length > 0) b.putLong(MediaMetadata.METADATA_KEY_DURATION, length);
            session.setMetadata(b.build());
            said = now;
            state = 0;
        }
        int s = paused ? PlaybackState.STATE_PAUSED : waits ? PlaybackState.STATE_BUFFERING : PlaybackState.STATE_PLAYING;
        long t = android.os.SystemClock.elapsedRealtime(), expected = state == PlaybackState.STATE_PLAYING ? place + t - told : place;
        if (s == state && (live || Math.abs(at - expected) < 2000)) return;
        state = s; place = at; told = t;
        session.setPlaybackState(new PlaybackState.Builder().setActions(PlaybackState.ACTION_PLAY | PlaybackState.ACTION_PAUSE | PlaybackState.ACTION_PLAY_PAUSE | PlaybackState.ACTION_STOP
            | PlaybackState.ACTION_SKIP_TO_NEXT | PlaybackState.ACTION_SKIP_TO_PREVIOUS | PlaybackState.ACTION_FAST_FORWARD | PlaybackState.ACTION_REWIND).setState(s, at, s == PlaybackState.STATE_PLAYING ? 1 : 0).build());
    }
    private int state;
    private long place, told;

    /** Only while the player can be seen: behind another app its buttons are for that one. */
    void on(boolean on) { if (session.isActive() != on) session.setActive(on); }
    void close() { session.setActive(false); session.release(); }
}
