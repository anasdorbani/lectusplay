package dev.couch.browser;

import android.annotation.SuppressLint;
import android.graphics.drawable.Drawable;
import android.view.Gravity;
import android.view.KeyEvent;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;

/** One photo over the whole screen. Left and right go on; OK starts and stops going on by itself. */
@SuppressLint("ViewConstructor")
@androidx.media3.common.util.UnstableApi
final class PhotoScreen extends FrameLayout implements Screen {
    private final MainActivity app;
    private final PhotosScreen from;
    private final Ui ui;
    private ImageView a, b;
    private final LinearLayout foot;
    private final TextView when, note;
    private int at;
    private boolean runs, closed;
    private final Runnable next = () -> { if (runs) step(1); }, calm = this::calm;

    PhotoScreen(MainActivity app, PhotosScreen from, int at, boolean runs) {
        super(app);
        this.app = app; this.from = from; this.at = at; this.runs = runs;
        ui = app.ui;
        setBackgroundColor(Ui.INK);
        setFocusable(true);
        if (android.os.Build.VERSION.SDK_INT >= 26) setDefaultFocusHighlightEnabled(false);
        for (int i = 0; i < 2; i++) { ImageView v = new ImageView(app); v.setScaleType(ImageView.ScaleType.FIT_CENTER); v.setAlpha(0f); addView(v, new LayoutParams(-1, -1)); if (i == 0) a = v; else b = v; }
        foot = ui.column();
        foot.setBackground(Ui.fade(Ui.INK));
        foot.setPadding(ui.px(90), ui.px(60), ui.px(90), ui.px(44));
        when = ui.text("", 32, 700, Ui.TEXT);
        note = ui.text("", 26, 500, Ui.SOFT);
        foot.addView(when);
        foot.addView(note, ui.lp(-1, -2, 0, 4));
        addView(foot, new LayoutParams(-1, -2, Gravity.BOTTOM));
        show();
        app.keepOn(runs);
    }

    private Yours.Thing now() { return from.all.get(at); }
    private void show() {
        Yours.Thing t = now();
        removeCallbacks(next);
        b.animate().cancel();
        b.setAlpha(0f);
        bringChildToFront(b);
        bringChildToFront(foot);
        final ImageView in = b, out = a;
        a = in; b = out;
        in.setImageDrawable((Drawable) null);
        app.pics.into(in, t.large(), 1920, new Pics.Got() {
            @Override public void on(android.graphics.Bitmap x) { if (in != a || closed) return; in.animate().alpha(1).setDuration(260).start(); out.animate().alpha(0).setDuration(260).start(); if (runs) postDelayed(next, 6000); }
            @Override public void none() { if (in == a && !closed) { out.setAlpha(0f); note.setText("This picture does not open"); if (runs) postDelayed(next, 2000); } }
        });
        when.setText(Yours.date(t.day()) + (t.taken().length() > 15 ? ", " + t.taken().substring(11, 16) : ""));
        note.setText(t.video() ? "Video, OK plays it" : t.text("Album"));
        foot.animate().cancel();
        foot.setAlpha(1);
        removeCallbacks(calm);
        postDelayed(calm, 3500);
        for (int i = 1; i < 3; i++) if (at + i < from.all.size() && from.all.get(at + i).large() != null) app.pics.ahead(from.all.get(at + i).large());
    }
    private void calm() { foot.animate().alpha(0).setDuration(300).start(); }
    private void step(int by) { int n = at + by; if (n < 0 || n >= from.all.size()) { if (runs) run(false); return; } at = n; show(); }
    private void run(boolean on) { runs = on; app.keepOn(on); removeCallbacks(next); app.say(on ? "Goes on by itself" : "Stays here", on ? R.drawable.ic_play : R.drawable.ic_pause, 1500); if (on) postDelayed(next, 1500); }

    private void open() {
        Yours.Thing t = now();
        if (!t.video()) { run(!runs); return; }
        for (TvDb.Service s : app.tv.services) if (s.library()) {
            Play p = new Play();
            Play.Version v = new Play.Version();
            v.item = new Item(); v.item.service = (short) s.id; v.item.kind = Item.MOVIE; v.item.xid = t.id; v.item.name = t.name;
            v.service = s;
            p.kind = Item.MOVIE; p.key = "extra:" + t.id; p.title = t.name; p.sub = Yours.date(t.day()); p.icon = t.picture(720);
            p.versions.add(v);
            app.watch(p, 0);
            return;
        }
        app.say("Switch LectusPlay Home on under TV services first", R.drawable.ic_info, 4000);
    }

    private void more() {
        Yours.Thing t = now();
        List<SidePanel.Item> l = new ArrayList<>();
        l.add(new SidePanel.Item(t.loved ? "Remove from favourites" : "Add to favourites", t.loved ? R.drawable.ic_heart_full : R.drawable.ic_heart, null, () -> app.tv.yours.love(t, !t.loved)));
        if (!t.video()) l.add(new SidePanel.Item(runs ? "Stop the slideshow" : "Slideshow", runs ? R.drawable.ic_pause : R.drawable.ic_play, null, () -> run(!runs)));
        l.add(new SidePanel.Item("About this photo", R.drawable.ic_info, null, () -> app.tv.atOnce(() -> app.tv.yours.one(t.id), (x, why) -> {
            if (x == null) { app.say(Home.says(why), R.drawable.ic_alert, 4000); return; }
            List<SidePanel.Item> m = new ArrayList<>();
            fact(m, x.name, R.drawable.ic_image);
            fact(m, (x.text("CameraMake") + " " + x.text("CameraModel")).trim(), R.drawable.ic_video);
            JSONObject o = x.o;
            List<String> f = new ArrayList<>();
            if (o.optInt("Width") > 0) f.add(o.optInt("Width") + " x " + o.optInt("Height"));
            if (o.optDouble("Aperture", 0) > 0) f.add("f/" + o.optDouble("Aperture"));
            if (o.optDouble("ExposureTime", 0) > 0) { double s = o.optDouble("ExposureTime"); f.add(s >= 1 ? s + " s" : "1/" + Math.round(1 / s) + " s"); }
            if (o.optInt("IsoSpeedRating") > 0) f.add("ISO " + o.optInt("IsoSpeedRating"));
            fact(m, android.text.TextUtils.join(", ", f), R.drawable.ic_gear);
            app.openPanel(Yours.date(x.day()), x.text("Album"), m);
        })));
        app.openPanel("Photo", null, l);
    }
    private static void fact(List<SidePanel.Item> l, String s, int icon) { if (!s.isEmpty()) l.add(new SidePanel.Item(s, icon, null, () -> { })); }

    @Override public void focusFirst() { requestFocus(); }
    @Override public void closed() { closed = true; removeCallbacks(next); removeCallbacks(calm); app.keepOn(false); }
    @Override public boolean key(KeyEvent e) {
        boolean once = e.getAction() == KeyEvent.ACTION_DOWN && e.getRepeatCount() == 0, down = e.getAction() == KeyEvent.ACTION_DOWN && e.getRepeatCount() % 4 == 0;
        switch (e.getKeyCode()) {
            case KeyEvent.KEYCODE_DPAD_RIGHT: case KeyEvent.KEYCODE_MEDIA_NEXT: case KeyEvent.KEYCODE_MEDIA_FAST_FORWARD: if (down) step(1); return true;
            case KeyEvent.KEYCODE_DPAD_LEFT: case KeyEvent.KEYCODE_MEDIA_PREVIOUS: case KeyEvent.KEYCODE_MEDIA_REWIND: if (down) step(-1); return true;
            case KeyEvent.KEYCODE_DPAD_CENTER: case KeyEvent.KEYCODE_ENTER: case KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE: if (once) open(); return true;
            case KeyEvent.KEYCODE_DPAD_UP: case KeyEvent.KEYCODE_DPAD_DOWN: case KeyEvent.KEYCODE_MENU: if (once) more(); return true;
        }
        return false;
    }
}
