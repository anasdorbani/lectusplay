package dev.couch.browser;

import android.content.SharedPreferences;
import android.database.Cursor;
import android.database.sqlite.SQLiteDatabase;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.util.Iterator;
import java.util.Map;

/** Everything the user set up, in one file. Lists that can be fetched again are left out. */
final class Backup {
    private static final String[] TABLES = {"service", "saved", "watched"};

    static String make(Tv tv, SharedPreferences couch) throws JSONException {
        JSONObject o = new JSONObject().put("app", "couch-browser").put("version", 1).put("couch", prefs(couch)).put("tv", prefs(tv.prefs));
        for (String t : TABLES) o.put(t, rows(tv, "SELECT * FROM " + t));
        o.put("kept", rows(tv, "SELECT * FROM kept"));
        o.put("channels", rows(tv, "SELECT k,t,v FROM home WHERE v IS NOT NULL AND (" + Records.LIVE + ")"));      // hidden ones, groups, order, names
        o.put("hidden", rows(tv, "SELECT service,kind,id,name,lang,genres,adult,hidden,ord,n FROM cat WHERE hidden=1"));
        return o.toString();
    }

    private static JSONObject prefs(SharedPreferences p) throws JSONException {
        JSONObject o = new JSONObject();
        for (Map.Entry<String, ?> e : p.getAll().entrySet()) o.put(e.getKey(), e.getValue());
        return o;
    }

    private static JSONArray rows(Tv tv, String sql) throws JSONException {
        JSONArray a = new JSONArray();
        try (Cursor c = tv.db.getReadableDatabase().rawQuery(sql, null)) {
            while (c.moveToNext()) {
                JSONObject o = new JSONObject();
                for (int i = 0; i < c.getColumnCount(); i++) o.put(c.getColumnName(i), c.getType(i) == Cursor.FIELD_TYPE_INTEGER ? (Object) c.getLong(i) : c.isNull(i) ? JSONObject.NULL : c.getString(i));
                a.put(o);
            }
        }
        return a;
    }

    /** Replaces what is there. Everything is read first, so a broken file changes nothing. */
    static void restore(Tv tv, SharedPreferences couch, String text) throws JSONException {
        JSONObject o = new JSONObject(text);
        if (!"couch-browser".equals(o.optString("app"))) throw new JSONException("not a backup of this app");
        JSONObject a = o.getJSONObject("couch"), b = o.getJSONObject("tv");
        SQLiteDatabase d = tv.db.getWritableDatabase();
        d.beginTransaction();
        try {
            for (String t : new String[]{"service", "saved", "watched", "kept", "cat", "item", "part", "prog", "guide", "home", "touched", "mark"}) d.delete(t, null, null);       // Home and this TV are compared from the start then
            for (String t : TABLES) fill(d, t, o.getJSONArray(t));
            if (o.has("kept")) fill(d, "kept", o.getJSONArray("kept"));
            if (o.has("channels")) { fill(d, "home", o.getJSONArray("channels")); d.execSQL("UPDATE home SET send=1"); }
            d.delete("touched", null, null);
            fill(d, "cat", o.getJSONArray("hidden"));
            d.execSQL("UPDATE service SET updated=0");
            d.setTransactionSuccessful();
            Ways.forget();
        } catch (android.database.SQLException e) {
            throw new JSONException("not a backup of this version");
        } finally {
            d.endTransaction();
        }
        prefs(couch, a);
        prefs(tv.prefs, b);
    }

    private static final java.util.Set<String> KNOWN = new java.util.HashSet<>(java.util.Arrays.asList(("k t v id kind name server user pass guide foundguide zone status expires screens used updated hls more way off ids sid who list key icon time parent title sub pos len done ver "
            + "service lang genres adult hidden ord n").split(" ")));

    private static void fill(SQLiteDatabase d, String table, JSONArray rows) throws JSONException {
        for (int i = 0; i < rows.length(); i++) {
            JSONObject r = rows.getJSONObject(i);
            android.content.ContentValues v = new android.content.ContentValues();
            for (Iterator<String> k = r.keys(); k.hasNext(); ) {
                String n = k.next();
                if (!KNOWN.contains(n)) continue;
                Object x = r.get(n);
                if (x instanceof Number) v.put(n, ((Number) x).longValue()); else if (x != JSONObject.NULL) v.put(n, String.valueOf(x));
            }
            d.insertOrThrow(table, null, v);
        }
    }

    private static void prefs(SharedPreferences p, JSONObject o) throws JSONException {
        SharedPreferences.Editor e = p.edit().clear();
        for (Iterator<String> i = o.keys(); i.hasNext(); ) {
            String k = i.next();
            Object v = o.get(k);
            if (v instanceof Boolean) e.putBoolean(k, (Boolean) v); else e.putString(k, String.valueOf(v));
        }
        e.commit();
    }
}
