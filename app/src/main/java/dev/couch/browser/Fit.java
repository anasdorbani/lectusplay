package dev.couch.browser;

import java.util.Locale;

/** Which size of the picture suits the line. Automatic goes down when the picture stops for loading, and up again once there has been plenty for a good while. */
final class Fit {
    /** The heights a server can bring a film down to, and the bits a second that go with them. */
    static final int[] HIGH = {1080, 720, 480}, BITS = {8000000, 4000000, 1500000};
    /** How long the picture may stand still: in the middle, at the beginning, and when it did so a moment ago. */
    private static final int STOP = 2500, BEGIN = 10000, AGAIN = 500, LATELY = 60000;
    private static final int CALM = 180000, LONGEST = 1800000, AHEAD = 20000;

    boolean auto = true;
    /** The height it is made in now; 0 for the film as it is. */
    int now;
    /** The film as it is does not open here, so that is no way up. */
    boolean broken;
    /** The server could not make it smaller, so that is no way down. */
    boolean stuck;
    private long since = -1, stop = -1, last = -LONGEST, rose = -LONGEST, calm = CALM;
    private boolean fresh;

    static String name(int high) { return high == 0 ? "As it is" : high >= 1080 ? "Full HD" : high >= 720 ? "HD" : "Small"; }
    static int bits(int high) { int b = 0; for (int i = 0; i < HIGH.length; i++) if (high > 0 && high <= HIGH[i]) b = BITS[i]; return b; }
    static String speed(long bits) { return bits >= 9500000 ? Math.round(bits / 1e6) + " Mbit/s" : String.format(Locale.US, "%.1f Mbit/s", bits / 1e6).replace(".0 ", " "); }

    /** Whether this size is of use for a film of that height and that many bits a second; 0 is not known. */
    static boolean helps(int size, int high, long bits) {
        if (high > 0 && size > high * 1.05) return false;
        boolean less = high == 0 || size < high * 0.95;
        return bits <= 0 ? less : bits > bits(size) * (less ? 1.1 : 1.5);
    }

    /** Whether the line is known to be slow. What comes in while a film loads in good time says nothing: it does not use the whole line. */
    boolean slow(boolean tight) { return tight || auto && now > 0 && !broken; }

    /** What the viewer picks. */
    void pick(int high, boolean itself) { now = high; auto = itself; stuck = false; since = stop = -1; }

    /**
     * Asked twice a second while a film plays; says the size that suits now, which is most often the one it has.
     * begins: nothing has been shown since it was opened or wound; speed: what comes in at this moment; line: what the line gives when it is used; ahead: ms that are here already; high, bits: of the film as it is.
     */
    int look(long t, boolean waits, boolean begins, long speed, long line, long ahead, int high, long bits) {
        if (!auto || stuck) return now;
        if (since < 0) since = t;
        if (!waits) {
            if (stop >= 0 && !fresh) last = t;
            stop = -1;
            return up(t, line, ahead, high, bits);
        }
        if (stop < 0) { stop = t; fresh = begins; }
        // With nothing at all coming in, a smaller picture would not come either.
        if (speed <= 0 || t - stop < (fresh ? BEGIN : t - last < LATELY ? AGAIN : STOP)) return now;
        int to = now;
        for (int h : HIGH) if ((now == 0 || h < now) && helps(h, high, bits)) { to = h; if (bits(h) * 1.3 <= speed) break; }
        if (to == now) return now;
        if (t - rose < LATELY * 2) calm = Math.min(LONGEST, calm * 2);         // it went up too early
        moved(t, to);
        return to;
    }

    private int up(long t, long line, long ahead, int high, long bits) {
        if (now == 0 || t - since < calm || ahead < AHEAD) return now;
        int to = !broken && line > (bits > 0 ? bits : 20000000) * 1.6 ? 0 : now;
        for (int h : HIGH) if (to == now && h > now && helps(h, high, bits) && line > bits(h) * 1.6) to = h;
        if (to == now) return now;
        rose = t;
        moved(t, to);
        return to;
    }

    private void moved(long t, int to) { now = to; since = t; stop = -1; }

    // ---------------------------------------------------------------- why the server converts

    /** One sentence. reasons: the server's, by the names Jellyfin gave them; who: "Home" or "Your server"; what: "movie", "episode". */
    static String why(Fit f, String reasons, String who, String what) {
        if (f.now > 0 && f.broken) return "This TV does not play the " + what + " as it is, so " + who + " converts it.";
        if (f.now > 0) return f.auto ? "The connection is slow just now, so " + who + " makes the " + what + " smaller." : who.substring(0, 1).toUpperCase(Locale.ROOT) + who.substring(1) + " makes the " + what + " smaller, as you chose.";
        return cause(reasons.split(",")[0].trim(), what) + ", so " + who + " converts it.";
    }

    private static String cause(String r, String what) {
        switch (r) {
            case "ContainerNotSupported": return "This TV does not open this kind of file";
            case "VideoCodecNotSupported": return "This TV does not know this kind of picture";
            case "VideoProfileNotSupported": case "VideoLevelNotSupported": case "VideoBitDepthNotSupported": case "VideoCodecTagNotSupported": return "This TV does not play this form of the picture";
            case "VideoResolutionNotSupported": return "The picture is larger than it may be here";
            case "VideoFramerateNotSupported": return "This TV does not play so many pictures a second";
            case "VideoRangeTypeNotSupported": return "This TV does not show this kind of HDR";
            case "AudioCodecNotSupported": case "AudioChannelsNotSupported": case "SecondaryAudioNotSupported": return "This TV does not know this kind of sound";
            case "SubtitleCodecNotSupported": return "These subtitles have to be drawn into the picture";
            case "ContainerBitrateExceedsLimit": case "VideoBitrateNotSupported": case "AudioBitrateNotSupported": return "The " + what + " is more than the connection may take";
            default: return "This TV does not play the " + what + " as it is";
        }
    }
}
