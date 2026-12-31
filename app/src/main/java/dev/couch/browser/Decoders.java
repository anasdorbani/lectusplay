package dev.couch.browser;

import android.media.MediaCodecInfo;
import android.media.MediaCodecInfo.CodecProfileLevel;
import android.media.MediaCodecList;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/** What this TV decodes by itself. Sound is no question: what the TV can't do, the app brings along. */
final class Decoders {
    static final class One {
        final String codec;
        int wide;
        /** Colours in ten bits, and the kinds of HDR in them. True when the TV does not say. */
        boolean ten = true, hdr = true;
        One(String codec, int wide) { this.codec = codec; this.wide = wide; }
    }

    private static final String[][] NAMES = {{"video/avc", "h264"}, {"video/hevc", "hevc"}, {"video/x-vnd.on2.vp8", "vp8"}, {"video/x-vnd.on2.vp9", "vp9"}, {"video/av01", "av1"}, {"video/mpeg2", "mpeg2video"}, {"video/mp4v-es", "mpeg4"}, {"video/3gpp", "h263"}, {"video/wvc1", "vc1"}};
    /** Profiles with ten bits, and those of them for HDR, by codec. */
    private static final int[] HEVC = {CodecProfileLevel.HEVCProfileMain10, 0x1000, 0x2000}, VP9 = {CodecProfileLevel.VP9Profile2, CodecProfileLevel.VP9Profile3, 0x1000, 0x2000, 0x4000, 0x8000}, AV1 = {2, 0x1000, 0x2000};
    private static final int DOLBY5 = CodecProfileLevel.DolbyVisionProfileDvheStn;

    private static Decoders one;
    final List<One> all = new ArrayList<>();
    /** The form of Dolby Vision that is nothing without a decoder for it: its colours are not those of other films. */
    boolean dolby;
    /** The TV said what it has. */
    final boolean sure;

    static synchronized Decoders of() { return one == null ? one = new Decoders() : one; }
    static synchronized void forget() { one = null; }

    private Decoders() {
        try {
            MediaCodecInfo[] l = new MediaCodecList(MediaCodecList.REGULAR_CODECS).getCodecInfos();
            for (String[] n : NAMES) {
                One o = new One(n[1], 0);
                boolean said = false, ten = false, hdr = false;
                for (MediaCodecInfo i : l) if (!i.isEncoder()) for (String t : i.getSupportedTypes()) if (t.equalsIgnoreCase(n[0])) {
                    MediaCodecInfo.CodecCapabilities c = i.getCapabilitiesForType(t);
                    MediaCodecInfo.VideoCapabilities v = c.getVideoCapabilities();
                    o.wide = Math.max(o.wide, v == null ? 1920 : v.getSupportedWidths().getUpper());
                    for (CodecProfileLevel p : c.profileLevels == null ? new CodecProfileLevel[0] : c.profileLevels) {
                        said = true;
                        ten |= has(tens(n[1]), p.profile);
                        hdr |= has(tens(n[1]), p.profile) && p.profile >= 0x1000;
                    }
                }
                if (said) { o.ten = ten; o.hdr = hdr; }
                if (o.wide > 0) all.add(o);
            }
            for (MediaCodecInfo i : l) if (!i.isEncoder()) for (String t : i.getSupportedTypes()) if (t.equalsIgnoreCase("video/dolby-vision"))
                for (CodecProfileLevel p : i.getCapabilitiesForType(t).profileLevels) dolby |= p.profile == DOLBY5;
        } catch (RuntimeException e) { Tv.log("decoders", e); }
        sure = !all.isEmpty();
        if (!sure) for (String c : new String[]{"h264", "hevc", "mpeg4"}) all.add(new One(c, 3840));      // it does not say; nearly all have these
    }

    private static int[] tens(String codec) { return codec.equals("hevc") ? HEVC : codec.equals("vp9") ? VP9 : codec.equals("av1") ? AV1 : new int[0]; }
    private static boolean has(int[] l, int p) { return Arrays.stream(l).anyMatch(x -> x == p); }

    /** The kinds of HDR that a server has to convert for this decoder, by the names of Jellyfin. */
    List<String> not(One o) {
        List<String> l = new ArrayList<>();
        if (!o.hdr) l.addAll(Arrays.asList("HDR10", "HDR10Plus", "DOVIWithHDR10", "DOVIWithEL", "DOVIWithHDR10Plus", "DOVIWithELHDR10Plus"));
        if (!dolby) l.add("DOVI");
        return l;
    }
}
