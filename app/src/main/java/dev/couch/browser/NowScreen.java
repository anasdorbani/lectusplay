package dev.couch.browser;

import android.annotation.SuppressLint;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.View;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;

/** What is heard now, over the whole screen: the cover, the line, the keys, and the words as they are sung. */
@SuppressLint("ViewConstructor")
@androidx.media3.common.util.UnstableApi
final class NowScreen extends Page implements Music.Heard {
    private final Music m;
    private final ImageView cover, toggle, heart, shuffle, repeat;
    private final TextView blank, title, by, at, of, chapter;
    private final TextView[] sung = new TextView[3];
    private final SoundLine line;
    private final LinearLayout keys;
    private final List<Object[]> words = new ArrayList<>();
    private String shown = "", wordsOf = "";
    private long aim = -1, moved;
    private final Runnable tick = this::tick;

    NowScreen(MainActivity app) {
        super(app, null);
        m = tv.music;
        theme();
        FrameLayout f = new FrameLayout(app);
        f.setClipToOutline(true);
        f.setBackground(ui.round(Ui.RAISED, 26));
        blank = ui.text("", 52, 700, Ui.TEXT);
        blank.setPadding(ui.px(36), 0, ui.px(36), ui.px(32));
        f.addView(blank, new LayoutParams(-1, -2, Gravity.BOTTOM));
        cover = new ImageView(app);
        cover.setScaleType(ImageView.ScaleType.CENTER_CROP);
        f.addView(cover, new LayoutParams(-1, -1));
        addView(f, ui.at(130, 210, 620, 620));
        LinearLayout r = ui.column();
        title = ui.title("", 62);
        title.setMaxLines(2);
        title.setEllipsize(android.text.TextUtils.TruncateAt.END);
        r.addView(title);
        by = ui.text("", 32, 600, Ui.SOFT);
        Ui.oneLine(by);
        r.addView(by, ui.lp(-1, -2, 0, 10));
        chapter = ui.text("", 28, 500, Ui.SOFT);
        Ui.oneLine(chapter);
        r.addView(chapter, ui.lp(-1, -2, 0, 8));
        for (int i = 0; i < 3; i++) { sung[i] = ui.text("", i == 1 ? 34 : 28, 600, i == 1 ? Ui.TEXT : Ui.DIM); sung[i].setMaxLines(2); r.addView(sung[i], ui.lp(-1, -2, 0, i == 0 ? 26 : 8)); }
        line = new SoundLine(app);
        line.setContentDescription("Timeline");
        line.setOnClickListener(v -> m.toggle());
        r.addView(line, ui.lp(-1, 44, -14, 26));
        LinearLayout t = ui.line();
        t.addView(at = ui.text("", 25, 600, Ui.TEXT));
        t.addView(new View(app), new LinearLayout.LayoutParams(0, 1, 1));
        t.addView(of = ui.text("", 25, 500, Ui.SOFT));
        r.addView(t, ui.lp(-1, 34, 0, 0));
        keys = ui.line();
        boolean book = m.book != null;
        shuffle = key("Shuffle", R.drawable.ic_dice, () -> { m.shuffle(); app.say(m.shuffled ? "Shuffled" : "In order", R.drawable.ic_dice, 1800); });
        key(book ? "10 seconds back" : "Previous", book ? R.drawable.ic_back10 : R.drawable.ic_previous, () -> { if (m.book != null) m.seek(m.position() - 10000); else m.previous(); });
        toggle = key("Pause", R.drawable.ic_pause, m::toggle);
        key(book ? "10 seconds on" : "Next", book ? R.drawable.ic_forward10 : R.drawable.ic_next, () -> { if (m.book != null) m.seek(m.position() + 10000); else m.next(); });
        repeat = key("Repeat", R.drawable.ic_reload, () -> { m.repeat((m.repeat + 1) % 3); app.say(m.repeat == 0 ? "Plays once" : m.repeat == 1 ? "Repeats all" : "Repeats this song", R.drawable.ic_reload, 1800); });
        heart = key("Favourite", R.drawable.ic_heart, () -> { Yours.Thing x = m.book != null ? m.book : m.now(); if (x != null) { tv.yours.love(x, !x.loved); show(); } });
        key(book ? "Chapters" : "Queue", R.drawable.ic_list, this::queue);
        key("More", R.drawable.ic_more, this::more);
        Ui.gone(shuffle, book);
        Ui.gone(repeat, book);
        r.addView(keys, ui.lp(-1, 92, -8, 22));
        LayoutParams p = ui.at(840, 0, 940, -2);
        p.gravity = Gravity.CENTER_VERTICAL;
        addView(r, p);
        m.hear(this, true);
        show();
        post(tick);
    }
    private ImageView key(String label, int icon, Runnable press) { ImageView v = ui.dot(label, icon, 84, press); keys.addView(v, ui.lp(84, 84, keys.getChildCount() == 0 ? 0 : 12, 0)); return v; }

    @Override public void music() { if (closed) return; if (!m.active()) { app.main().post(() -> { if (!closed && app.screen() == this) app.pop(); }); return; } show(); }
    @Override public void closed() { super.closed(); m.hear(this, false); removeCallbacks(tick); }
    @Override public void focusFirst() { toggle.requestFocus(); }

    private void show() {
        Yours.Thing t = m.now();
        if (t == null) return;
        Yours.Thing x = m.book != null ? m.book : t;
        toggle.setImageResource(m.plays() ? R.drawable.ic_pause : R.drawable.ic_play);
        toggle.setContentDescription(m.plays() ? "Pause" : "Play");
        heart.setImageResource(x.loved ? R.drawable.ic_heart_full : R.drawable.ic_heart);
        shuffle.setAlpha(m.shuffled ? 1 : .55f);
        repeat.setAlpha(m.repeat > 0 ? 1 : .55f);
        title.setText(x.name);
        by.setText(!m.trouble.isEmpty() ? m.trouble : x.maker());
        by.setTextColor(m.trouble.isEmpty() ? Ui.SOFT : Loading.WARN);
        if (shown.equals(x.id)) return;
        shown = x.id;
        blank.setText(x.name);
        blank.setVisibility(VISIBLE);
        cover.setImageDrawable(null);
        String pic = x.picture(720);
        if (pic != null) app.pics.into(cover, pic, ui.px(620), new Pics.Got() { @Override public void on(android.graphics.Bitmap b) { blank.setVisibility(INVISIBLE); ui.learn(pic, b); ground(ui.tone(x.name, pic)); } });
        else ground(Ui.toneOf(x.name));
        words.clear();
        for (TextView s : sung) { s.setText(""); Ui.gone(s, true); }
        wordsOf = t.id;
        if (t.o.optBoolean("HasLyrics")) tv.calmly(() -> Yours.all(tv.yours.ask("/Audio/" + t.id + "/Lyrics").optJSONArray("Lyrics")), (l, why) -> {
            if (closed || l == null || !wordsOf.equals(t.id)) return;
            for (JSONObject o : l) words.add(new Object[]{o.isNull("Start") ? -1L : o.optLong("Start") / 10000, o.optString("Text")});
        });
    }

    private void tick() {
        if (closed) return;
        long now = aim >= 0 ? aim : m.position(), len = m.length();
        if (aim >= 0 && android.os.SystemClock.uptimeMillis() - moved > 700) { m.seek(aim); aim = -1; }
        line.part(len > 0 ? now / (float) len : 0);
        Loading.set(at, SeekBarView.clock((int) (now / 1000)));
        Loading.set(of, len > 0 ? SeekBarView.clock((int) (len / 1000)) : "");
        sing(now);
        String c = "";
        if (m.book != null) for (JSONObject o : chapters()) if (o.optLong("StartPositionTicks") / 10000 <= now) c = o.optString("Name");
        Loading.set(chapter, c);
        Ui.gone(chapter, c.isEmpty());
        postDelayed(tick, 250);
    }
    private void sing(long now) {
        if (words.isEmpty() || (Long) words.get(0)[0] < 0) return;
        int i = -1;
        while (i + 1 < words.size() && (Long) words.get(i + 1)[0] <= now + 200) i++;
        for (int k = 0; k < 3; k++) { int n = i - 1 + k; Loading.set(sung[k], n >= 0 && n < words.size() ? (String) words.get(n)[1] : " "); Ui.gone(sung[k], false); }
    }
    private List<JSONObject> chapters() { return Yours.all(m.book == null ? null : m.book.o.optJSONArray("Chapters")); }

    private void queue() {
        List<SidePanel.Item> l = new ArrayList<>();
        if (m.book != null) {
            long now = m.position();
            List<JSONObject> c = chapters();
            for (int i = 0; i < c.size(); i++) {
                long from = c.get(i).optLong("StartPositionTicks") / 10000;
                boolean here = from <= now && (i + 1 == c.size() || c.get(i + 1).optLong("StartPositionTicks") / 10000 > now);
                SidePanel.Item it = SidePanel.Item.check(c.get(i).optString("Name").isEmpty() ? "Chapter " + (i + 1) : c.get(i).optString("Name"), SeekBarView.clock((int) (from / 1000)), here, () -> m.seek(from));
                if (here) it.front();
                l.add(it);
            }
        } else for (int i = Math.max(0, m.at - 20); i < Math.min(m.queue.size(), m.at + 80); i++) {
            final int n = i;
            SidePanel.Item it = SidePanel.Item.check(m.queue.get(i).name, m.queue.get(i).maker(), i == m.at, () -> m.go(n));
            if (i == m.at) it.front();
            l.add(it);
        }
        if (l.isEmpty()) app.say("It has no chapters", R.drawable.ic_info, 2500); else app.openPanel(m.book != null ? "Chapters" : "Queue", m.from, l);
    }

    private void more() {
        List<SidePanel.Item> l = new ArrayList<>();
        Yours.Thing t = m.now();
        if (t == null) return;
        SidePanel.Item s = new SidePanel.Item("Speed", R.drawable.ic_speed, pace(), null);
        if (m.book != null) { s.shift = d -> { float[] all = {.75f, 1, 1.1f, 1.25f, 1.5f, 1.75f, 2}; int i = 1; for (int k = 0; k < all.length; k++) if (Math.abs(all[k] - m.speed()) < .01f) i = k; m.speed(all[(i + d + all.length) % all.length]); return pace(); }; l.add(s); }
        long left = app.soundSleep - System.currentTimeMillis();
        l.add(new SidePanel.Item("Sleep timer", R.drawable.ic_moon, left > 0 ? Tv.minutes((int) (left / 1000) + 59) : "Off", this::sleep));
        if (!words.isEmpty()) l.add(new SidePanel.Item("All the words", R.drawable.ic_type, null, () -> { List<SidePanel.Item> w = new ArrayList<>(); for (Object[] o : words) if (!((String) o[1]).trim().isEmpty()) { long at = (Long) o[0]; w.add(new SidePanel.Item((String) o[1], 0, null, () -> { if (at >= 0) m.seek(at); })); } app.openPanel(t.name, t.maker(), w); }));
        if (m.book == null) l.add(new SidePanel.Item("This song", R.drawable.ic_music, t.name, () -> MusicScreen.options(app, t)));
        l.add(new SidePanel.Item("Stop", R.drawable.ic_stop, null, m::stop));
        app.openPanel("More", null, l);
    }
    private String pace() { float f = m.speed(); return f == 1 ? "Normal" : f + "x"; }
    private void sleep() {
        List<SidePanel.Item> l = new ArrayList<>();
        for (int n : new int[]{0, 15, 30, 45, 60, 90}) l.add(new SidePanel.Item(n == 0 ? "Off" : Tv.minutes(n * 60), n == 0 ? R.drawable.ic_off : R.drawable.ic_moon, null, () -> app.sleepSound(n)));
        app.openPanel("Sleep timer", "The sound stops by itself", l);
    }

    @Override public boolean key(KeyEvent e) {
        int k = e.getKeyCode();
        boolean down = e.getAction() == KeyEvent.ACTION_DOWN, once = down && e.getRepeatCount() == 0, on = k == KeyEvent.KEYCODE_DPAD_RIGHT || k == KeyEvent.KEYCODE_MEDIA_FAST_FORWARD;
        if (k == KeyEvent.KEYCODE_MENU) { if (once) more(); return true; }
        if (line.hasFocus() && (k == KeyEvent.KEYCODE_DPAD_LEFT || k == KeyEvent.KEYCODE_DPAD_RIGHT) || k == KeyEvent.KEYCODE_MEDIA_FAST_FORWARD || k == KeyEvent.KEYCODE_MEDIA_REWIND) {
            if (down) { aim = Math.max(0, Math.min(m.length() - 1000, (aim >= 0 ? aim : m.position()) + (on ? 10000 : -10000) * (e.getRepeatCount() > 15 ? 3 : 1))); moved = android.os.SystemClock.uptimeMillis(); }
            return true;
        }
        return app.soundKey(e);
    }
}
