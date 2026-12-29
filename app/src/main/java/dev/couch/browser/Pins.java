package dev.couch.browser;

import org.json.JSONException;
import org.json.JSONObject;

/**
 * Everybody's PIN, as docs/home.md has it: "pin|5" is {salt, hash}. Working that out takes a moment on a TV, so a quick check of the one in use is kept beside it, here only.
 * The PIN from before there were several is such a quick check without a record; it gets its record when it is typed the next time.
 */
final class Pins {
    private Pins() { }

    /** The quick check and the record it belongs to: "<check> <hash>". */
    private static String[] near(Tv tv, int who) {
        String s = tv.set("pin:" + who, "");
        if (s.isEmpty() && who == tv.admin() && !tv.set("pin", "").isEmpty()) s = tv.set("pin", "") + " ";
        return s.isEmpty() ? null : s.split(" ", 2);
    }
    private static JSONObject record(Tv tv, int who) { return tv.db.kept("pin|" + who); }

    static boolean has(Tv tv, int who) { String[] n = near(tv, who); return n != null && n[1].isEmpty() || record(tv, who) != null; }

    /** False: the answer takes a moment, and does not belong on the screen's thread. */
    static boolean quick(Tv tv, int who) { String[] n = near(tv, who); JSONObject r = record(tv, who); return r == null || n != null && (n[1].isEmpty() || n[1].equals(r.optString("hash"))); }

    static boolean is(Tv tv, int who, String typed) {
        JSONObject r = record(tv, who);
        if (quick(tv, who)) {
            String[] n = near(tv, who);
            if (n == null || r == null && !n[1].isEmpty() || !tv.hash(typed).equals(n[0])) return false;
            if (n[1].isEmpty()) tv.ask(() -> { write(tv, who, typed); return null; }, null);
            return true;
        }
        if (!Records.pin(typed, r.optString("salt")).equalsIgnoreCase(r.optString("hash"))) return false;
        tv.prefs.edit().putString("pin:" + who, tv.hash(typed) + " " + r.optString("hash")).apply();
        return true;
    }

    /** Null takes it away. */
    static void set(Tv tv, int who, String digits) {
        android.content.SharedPreferences.Editor e = tv.prefs.edit();
        if (who == tv.admin()) e.putString("pin", "");
        if (digits == null) { e.remove("pin:" + who).apply(); if (record(tv, who) != null) tv.db.keep("pin|" + who, null); return; }
        e.putString("pin:" + who, tv.hash(digits) + " ").apply();
        tv.ask(() -> { write(tv, who, digits); return null; }, null);
    }

    /** The one from before belongs to whoever was the admin then. */
    static void settle(Tv tv) { String old = tv.set("pin", ""); if (!old.isEmpty()) tv.prefs.edit().putString("pin:" + tv.admin(), old + " ").putString("pin", "").apply(); }

    private static void write(Tv tv, int who, String digits) {
        byte[] salt = new byte[16];
        new java.security.SecureRandom().nextBytes(salt);
        String hash = Records.pin(digits, hex(salt)), near = tv.hash(digits);
        synchronized (Pins.class) {
            String[] n = near(tv, who);
            if (n == null || !n[1].isEmpty() || !n[0].equals(near)) return;      // changed or taken away meanwhile
            try { tv.db.keep("pin|" + who, new JSONObject().put("salt", hex(salt)).put("hash", hash)); } catch (JSONException e) { throw new IllegalStateException(e); }
            android.content.SharedPreferences.Editor e = tv.prefs.edit().putString("pin:" + who, near + " " + hash);
            if (who == tv.admin()) e.putString("pin", "");
            e.apply();
        }
    }

    private static String hex(byte[] b) { StringBuilder s = new StringBuilder(); for (byte x : b) s.append(String.format(java.util.Locale.US, "%02x", x)); return s.toString(); }
}
