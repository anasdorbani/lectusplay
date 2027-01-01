package dev.couch.browser;

import android.annotation.SuppressLint;
import android.app.AlarmManager;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.net.Uri;
import android.os.Build;
import android.os.IBinder;
import android.os.PowerManager;
import android.util.Log;
import android.widget.Toast;

import java.io.BufferedOutputStream;
import java.io.ByteArrayInputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.FilterOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.HashMap;
import java.util.LinkedHashSet;
import java.util.Map;
import java.util.Set;

/** Records channels to this device, now or later, and reminds about programmes. */
public final class Recorder extends Service {
    static final long SPARE = 300L << 20;                  // never fill the TV up completely
    private static final Map<Long, Job> jobs = new HashMap<>();
    /** The player's own buffer, when it is showing a channel. */
    interface Tap { LiveBuffer on(String key); }
    static Tap tap = k -> null;

    static File dir(Context c) {
        File d = c.getExternalFilesDir("recordings");
        if (d == null) d = new File(c.getFilesDir(), "recordings");
        d.mkdirs();
        return d;
    }

    static synchronized boolean busy(long id) { return jobs.containsKey(id); }
    static synchronized java.util.List<TvDb.Todo> running() { java.util.List<TvDb.Todo> l = new java.util.ArrayList<>(); for (Job j : jobs.values()) l.add(j.t); return l; }
    static synchronized TvDb.Todo recording(String key) { for (Job j : jobs.values()) if (j.t.key.equals(key)) return j.t; return null; }

    // ---- planning

    private static PendingIntent alarm(Context c, TvDb.Todo t) {
        return PendingIntent.getBroadcast(c, (int) t.id, new Intent(c, Alarm.class).setData(Uri.parse("couch://todo/" + t.id)), PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
    }

    @SuppressLint("MissingPermission") static void plan(Context c, TvDb.Todo t) {
        AlarmManager a = (AlarmManager) c.getSystemService(Context.ALARM_SERVICE);
        long at = Math.max(System.currentTimeMillis() + 500, t.start - (t.record ? 30000 : 0));
        if (Build.VERSION.SDK_INT < 31 || a.canScheduleExactAlarms()) a.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, alarm(c, t));
        else a.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, alarm(c, t));
    }

    static TvDb.Todo add(Context c, Tv tv, Item item, TvDb.Show s, boolean record) {
        TvDb.Todo t = new TvDb.Todo();
        t.record = record; t.service = item.service; t.key = item.key(); t.channel = item.name; t.title = s.title.isEmpty() ? item.name : s.title;
        t.start = s.start; t.stop = s.stop + (record ? tv.num("extra", 3) * 60000L : 0); t.state = "wait";
        tv.db.save(t);
        if (record && s.start <= System.currentTimeMillis()) begin(c, t); else plan(c, t);
        return t;
    }

    static void begin(Context c, TvDb.Todo t) {
        Intent i = new Intent(c, Recorder.class).putExtra("id", t.id);
        if (Build.VERSION.SDK_INT >= 26) c.startForegroundService(i); else c.startService(i);
    }

    static void cancel(Context c, Tv tv, TvDb.Todo t) {
        ((AlarmManager) c.getSystemService(Context.ALARM_SERVICE)).cancel(alarm(c, t));
        Job j;
        synchronized (Recorder.class) { j = jobs.get(t.id); }
        if (j != null) j.stop(); else if (t.state.equals("wait")) tv.db.drop(t);
    }

    static void delete(Tv tv, TvDb.Todo t) {
        if (t.file != null) new File(t.file).delete();
        tv.db.drop(t);
        tv.db.unwatch(tv.who(), "rec:" + t.id);
    }

    /** After a restart alarms are gone, and a recording that was running is not running any more. */
    static void restore(Context c, Tv tv) {
        long now = System.currentTimeMillis();
        for (TvDb.Todo t : tv.db.todos()) {
            if (t.state.equals("now") && !busy(t.id)) {
                if (t.stop > now + 60000) { begin(c, t); continue; }
                File f = t.file == null ? null : new File(t.file);     // the size was never written down
                t.bytes = f == null ? 0 : f.length();
                if (t.bytes > 0) t.stop = Math.max(t.start, Math.min(t.stop, f.lastModified()));
                t.state = t.bytes > 0 ? "done" : "failed"; t.note = "Cut short"; tv.db.save(t);
            }
            if (!t.state.equals("wait")) continue;
            if (t.stop > now) plan(c, t);
            else if (t.record) { t.state = "failed"; t.note = "The Fire TV was off"; tv.db.save(t); }
            else tv.db.drop(t);
        }
    }

    public static final class Alarm extends BroadcastReceiver {
        @Override public void onReceive(Context c, Intent i) {
            Tv tv = Tv.get(c);
            if (Intent.ACTION_BOOT_COMPLETED.equals(i.getAction()) || Intent.ACTION_MY_PACKAGE_REPLACED.equals(i.getAction())) {
                restore(c, tv); HomeHere.again(tv);
                // Android 10 and later let only an app with the right to be over others open itself.
                if (Intent.ACTION_BOOT_COMPLETED.equals(i.getAction()) && tv.on("startboot", false)) try { c.startActivity(new Intent(c, MainActivity.class).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)); } catch (RuntimeException e) { /* it stays closed */ }
                return;
            }
            if (i.getData() == null || i.getData().getLastPathSegment() == null) return;
            TvDb.Todo t = tv.db.todo(Long.parseLong(i.getData().getLastPathSegment()));
            if (t == null || !t.state.equals("wait")) return;
            if (t.record) { begin(c, t); return; }
            tv.db.drop(t);
            if (tv.locked() || !tv.db.sees(tv.limits(), t.key)) return;      // somebody else asked for it, and who watches now does not have this channel
            MainActivity a = MainActivity.showing;
            if (a != null) a.remind(t);
            else Toast.makeText(c, t.title + " is starting on " + t.channel, Toast.LENGTH_LONG).show();
        }
    }

    // ---- the work itself

    @Override public IBinder onBind(Intent i) { return null; }

    @Override public int onStartCommand(Intent i, int flags, int startId) {
        note("Recording");
        TvDb.Todo t = i == null ? null : Tv.get(this).db.todo(i.getLongExtra("id", -1));
        synchronized (Recorder.class) {
            if (t == null || jobs.containsKey(t.id)) { if (jobs.isEmpty()) stopSelf(); return START_NOT_STICKY; }
            Job j = new Job(t);
            jobs.put(t.id, j);
            note("Recording " + t.title);
            new Thread(j, "record").start();
        }
        return START_NOT_STICKY;
    }

    private void note(String words) {
        NotificationManager m = (NotificationManager) getSystemService(NOTIFICATION_SERVICE);
        Notification.Builder b;
        if (Build.VERSION.SDK_INT >= 26) {
            m.createNotificationChannel(new NotificationChannel("rec", "Recordings", NotificationManager.IMPORTANCE_LOW));
            b = new Notification.Builder(this, "rec");
        } else b = new Notification.Builder(this);
        Notification n = b.setSmallIcon(R.drawable.ic_record).setContentTitle(words).setOngoing(true)
                .setContentIntent(PendingIntent.getActivity(this, 0, new Intent(this, MainActivity.class), PendingIntent.FLAG_IMMUTABLE)).build();
        if (Build.VERSION.SDK_INT >= 29) startForeground(7, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC); else startForeground(7, n);
    }

    private final class Job implements Runnable {
        final TvDb.Todo t;
        private volatile boolean stopped;
        private volatile Thread thread;

        Job(TvDb.Todo t) { this.t = t; }

        void stop() {
            stopped = true;
            Http.drop(this);
            Thread h = thread;
            if (h != null) h.interrupt();
        }

        private boolean more() { return !stopped && System.currentTimeMillis() < t.stop; }

        @Override public void run() {
            thread = Thread.currentThread();
            Tv tv = Tv.get(Recorder.this);
            PowerManager.WakeLock lock = ((PowerManager) getSystemService(POWER_SERVICE)).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "couch:record");
            lock.acquire(Math.max(60000, t.stop - System.currentTimeMillis() + 60000));
            File f = t.file != null ? new File(t.file) : new File(dir(Recorder.this), t.id + ".ts");
            if (t.file == null) t.start = Math.max(t.start, System.currentTimeMillis());     // joined half way
            t.file = f.getPath();
            t.state = "now";
            tv.db.save(t);
            tv.changed();
            String trouble = null;
            final Thread me = thread;
            final Net.Watcher w = moved -> { if (Net.online) me.interrupt(); };      // no need to sit out the pause
            Net.on(Recorder.this, w);
            try (Counted out = new Counted(new BufferedOutputStream(new FileOutputStream(f, true), 1 << 18), f)) {
                int empty = 0;
                while (more() && empty < 40) {
                    long before = out.n;
                    TvDb.Service s = tv.service(Integer.parseInt(t.key.split(":")[0]));
                    String way = s == null ? null : Ways.now(s);
                    try { once(tv, out); }
                    catch (Full e) { trouble = "The Fire TV is full"; break; }
                    catch (IOException | RuntimeException e) { if (Log.isLoggable("Couch", Log.DEBUG)) Log.d("Couch", "recording", e); if (s != null && more() && tv.sync.find(s, way) == Ways.MOVED) continue; }
                    empty = out.n > before || !Net.online ? 0 : empty + 1;
                    if (more()) try { Thread.sleep(Math.min(15000, 1000L * (empty + 1))); } catch (InterruptedException ignored) { }
                }
                if (trouble == null && more()) trouble = f.length() + out.n == 0 ? "The channel sent no picture" : "Cut short";
            } catch (IOException e) {
                trouble = "Could not write the file";
            }
            Net.off(w);
            Thread.interrupted();
            t.bytes = f.length();
            if (t.stop > System.currentTimeMillis()) t.stop = System.currentTimeMillis();
            t.state = t.bytes > 0 ? "done" : "failed";
            t.note = trouble;
            if (t.bytes == 0) { f.delete(); t.file = null; }
            tv.db.save(t);
            if (lock.isHeld()) lock.release();
            synchronized (Recorder.class) {
                jobs.remove(t.id);
                if (jobs.isEmpty()) { stopForeground(true); stopSelf(); }
            }
            tv.changed();
        }

        private void once(Tv tv, Counted out) throws IOException {
            out.join();
            LiveBuffer b = tap.on(t.key);
            if (b != null) {                                 // being watched: copy what the player already receives
                b.copy(out);
                try {
                    long last = -1;
                    while (more() && tap.on(t.key) == b) {
                        Thread.sleep(2000);
                        if (out.full) throw new Full();
                        if (out.n == last && System.currentTimeMillis() % 5 == 0) b.copy(out);
                        last = out.n;
                    }
                } catch (InterruptedException ignored) {
                } finally {
                    b.copy(null);
                }
                return;
            }
            String[] k = t.key.split(":", 3);
            TvDb.Service s = tv.service(Integer.parseInt(k[0]));
            if (s == null) { stopped = true; return; }
            Item i = new Item();
            i.service = (short) s.id; i.kind = Item.LIVE; i.xid = k[2];
            String direct = null;
            try (android.database.Cursor c = tv.db.getReadableDatabase().rawQuery("SELECT url FROM item WHERE service=? AND kind=0 AND xid=?", new String[]{"" + s.id, k[2]})) { if (c.moveToNext()) direct = c.getString(0); }
            Playing own = s.jellyfin() ? Playing.open(s, i.xid, "", true, false, 0) : null;      // the server has to open it first
            String url = own != null ? own.url : Shared.by(s, i, Sync.play(s, i, null, direct, false));
            try (okhttp3.Response r = Http.connect(this, url, 20000)) {
                if (r.code() >= 400) throw new Http.Refused(r.code(), "");
                InputStream in = r.body().byteStream();
                byte[] d = new byte[65536];
                int n = 0;                                    // the first piece can be shorter than the word that tells a list from a film
                for (int more; n < 7 && (more = in.read(d, n, d.length - n)) > 0; ) n += more;
                if (n > 6 && new String(d, 0, 7, "ISO-8859-1").equals("#EXTM3U")) {
                    ByteArrayInputStream head = new ByteArrayInputStream(Http.all(new java.io.SequenceInputStream(new ByteArrayInputStream(d, 0, n), in), 1 << 20));
                    playlist(r.request().url().toString(), new String(Http.all(head, 1 << 20)), out);
                    return;
                }
                for (; n > 0 && more(); n = in.read(d)) { if (tap.on(t.key) != null) return; out.write(d, 0, n); if (out.full) throw new Full(); }
            } finally {
                Http.drop(this);
                if (own != null) own.over(0);
            }
        }

        /** Channels sent as a playlist of short files: fetch each new one and join them. */
        private void playlist(String url, String text, OutputStream out) throws IOException {
            Set<String> had = new LinkedHashSet<>();
            boolean first = true;
            while (more()) {
                String[] lines = text.split("\\r?\\n");
                String best = null;
                long rate = -1;
                for (int i = 0; i < lines.length - 1; i++) if (lines[i].startsWith("#EXT-X-STREAM-INF")) {
                    java.util.regex.Matcher m = java.util.regex.Pattern.compile("[:,]BANDWIDTH=(\\d+)").matcher(lines[i]);
                    long r = m.find() ? Long.parseLong(m.group(1)) : 0;
                    if (r > rate) { rate = r; best = lines[i + 1].trim(); }
                }
                if (best != null) { url = new java.net.URL(new java.net.URL(url), best).toString(); text = Http.text(url); continue; }
                if (text.contains("#EXT-X-KEY") && !text.contains("METHOD=NONE")) throw new IOException("protected");
                long seq = 0;
                int wait = 4;
                for (String l : lines) {
                    if (l.startsWith("#EXT-X-MEDIA-SEQUENCE:")) seq = Long.parseLong(l.substring(22).trim());
                    else if (l.startsWith("#EXT-X-TARGETDURATION:")) wait = Math.max(1, (int) Double.parseDouble(l.substring(22).trim()));
                    else if (!l.isEmpty() && !l.startsWith("#")) {
                        String id = seq++ + "";
                        if (had.add(id) && !first && more()) try (InputStream in = Http.open(new java.net.URL(new java.net.URL(url), l.trim()).toString(), 20000)) {
                            byte[] d = new byte[65536];
                            for (int n; (n = in.read(d)) > 0; ) out.write(d, 0, n);
                            if (((Counted) out).full) throw new Full();
                        }
                    }
                }
                first = false;
                try { Thread.sleep(wait * 500L); } catch (InterruptedException e) { return; }
                text = Http.text(url);
            }
        }
    }

    private static final class Full extends IOException { }

    private static final class Counted extends FilterOutputStream {
        volatile long n;
        volatile boolean full;
        private final File f;
        private long check;
        // Each new connection starts its own clock. The file needs one clock that runs on, or its length is wrong and it can't be wound.
        private static final int P = LiveBuffer.PACKET;
        private static final long ROUND = 1L << 33;
        private final byte[] b = new byte[P * 1000];
        private int have;
        private long shift, last = -1, end = -1;
        private boolean fresh = true, plain;

        Counted(OutputStream o, File f) throws IOException {
            super(o);
            this.f = f;
            long len = f.length() / P * P;
            if (len == 0) return;
            try (java.io.RandomAccessFile r = new java.io.RandomAccessFile(f, "rw")) {      // going on after a restart: where was the clock
                int k = (int) Math.min(len, b.length);
                r.seek(len - k);
                r.readFully(b, 0, k);
                if (b[0] != 0x47) return;
                r.setLength(len);
                fresh = false;
                for (int i = 0; i < k; i += P) if (b[i] == 0x47) clocks(b, i);
                fresh = true;
            }
        }

        synchronized void join() { have = 0; fresh = true; plain = false; }

        private static long apart(long a, long b) { long d = a - b & ROUND - 1; return d > ROUND / 2 ? d - ROUND : d; }

        private long moved(long v) {
            if (end >= 0 && (fresh || Math.abs(apart(v, last)) > 900000)) shift = end + 3600 - v;
            fresh = false;
            last = v;
            long o = v + shift & ROUND - 1;
            if (end < 0 || apart(o, end) > 0) end = o;
            return o;
        }

        private void clocks(byte[] b, int p) {
            int kind = b[p + 3] >> 4 & 3, at = p + 4 + ((kind & 2) != 0 ? 1 + (b[p + 4] & 0xff) : 0);
            if ((kind & 2) != 0 && (b[p + 4] & 0xff) >= 7 && (b[p + 5] & 0x10) != 0) {
                long v = moved((b[p + 6] & 0xffL) << 25 | (b[p + 7] & 0xffL) << 17 | (b[p + 8] & 0xffL) << 9 | (b[p + 9] & 0xffL) << 1 | (b[p + 10] & 0xffL) >> 7);
                b[p + 6] = (byte) (v >> 25); b[p + 7] = (byte) (v >> 17); b[p + 8] = (byte) (v >> 9); b[p + 9] = (byte) (v >> 1); b[p + 10] = (byte) (b[p + 10] & 0x7f | (v & 1) << 7);
            }
            if ((b[p + 1] & 0x40) == 0 || (kind & 1) == 0 || (b[p + 3] & 0xc0) != 0 || at + 19 > p + P || b[at] != 0 || b[at + 1] != 0 || b[at + 2] != 1) return;
            int id = b[at + 3] & 0xff;
            if (id != 0xbd && id != 0xfd && (id < 0xc0 || id > 0xef)) return;
            if ((b[at + 7] & 0x80) != 0) stamp(b, at + 9);
            if ((b[at + 7] & 0x40) != 0) stamp(b, at + 14);
        }

        private void stamp(byte[] b, int p) {
            long v = moved((b[p] & 0x0eL) << 29 | (b[p + 1] & 0xffL) << 22 | (b[p + 2] & 0xfeL) << 14 | (b[p + 3] & 0xffL) << 7 | (b[p + 4] & 0xffL) >> 1);
            b[p] = (byte) (b[p] & 0xf1 | v >> 29 & 0x0e); b[p + 1] = (byte) (v >> 22); b[p + 2] = (byte) (v >> 14 | 1); b[p + 3] = (byte) (v >> 7); b[p + 4] = (byte) (v << 1 | 1);
        }

        private void put(byte[] d, int from, int len) throws IOException { out.write(d, from, len); n += len; }

        @Override public synchronized void write(byte[] b, int from, int len) throws IOException {
            if (n >= check) { check = n + (16 << 20); if (f.getParentFile().getUsableSpace() < SPARE) full = true; }
            if (full) throw new IOException("full");
            while (len > 0 && !plain) {
                int k = Math.min(len, this.b.length - have);
                System.arraycopy(b, from, this.b, have, k);
                have += k; from += k; len -= k;
                packets();
            }
            if (len > 0) put(b, from, len);
        }

        private void packets() throws IOException {
            int at = 0, from = 0;
            while (have - at >= P * 2) {
                if (b[at] == 0x47 && b[at + P] == 0x47) { clocks(b, at); at += P; continue; }
                put(b, from, at - from);
                int s = at + 1;
                while (s + P < have && !(b[s] == 0x47 && b[s + P] == 0x47)) s++;
                if (n == 0 && s > P * 2) { plain = true; put(b, 0, have); have = 0; return; }          // not a transport stream
                from = at = s;
            }
            put(b, from, at - from);
            System.arraycopy(b, at, b, 0, have -= at);
        }
        @Override public synchronized void close() throws IOException { super.close(); }
    }
}
