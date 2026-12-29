package dev.couch.browser;

import android.media.AudioAttributes;
import android.media.AudioFormat;
import android.media.AudioManager;
import android.media.AudioTrack;

/** Whether sound gets out at all. With the TV switched off, a Fire TV takes no more sound, and a picture that waits for it stands still for ever. */
final class Sound {
    private Sound() {}

    /** Plays a moment of silence and looks whether it moves on. Takes up to a second, so off the screen's thread. */
    static boolean moves() {
        AudioTrack t = null;
        try {
            byte[] quiet = new byte[48000 * 4 / 2];
            t = new AudioTrack(new AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA).build(),
                    new AudioFormat.Builder().setSampleRate(48000).setEncoding(AudioFormat.ENCODING_PCM_16BIT).setChannelMask(AudioFormat.CHANNEL_OUT_STEREO).build(),
                    quiet.length, AudioTrack.MODE_STREAM, AudioManager.AUDIO_SESSION_ID_GENERATE);
            t.write(quiet, 0, quiet.length, AudioTrack.WRITE_NON_BLOCKING);
            t.play();
            for (int i = 0; i < 10; i++) { Thread.sleep(100); if (t.getPlaybackHeadPosition() > 0) return true; }
            return false;
        } catch (RuntimeException e) {
            return true;                                            // it cannot be told: then nothing waits for it
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            return true;
        } finally {
            if (t != null) t.release();
        }
    }
}
