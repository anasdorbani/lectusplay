package dev.couch.browser;

import android.content.Context;
import android.content.res.ColorStateList;
import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.text.TextUtils;
import android.view.Gravity;
import android.view.View;
import android.widget.FrameLayout;
import android.widget.HorizontalScrollView;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

/** Shared look. Sizes are in the design's 1920 x 1080 pixels. */
final class Ui {
    /** Behind everything, and for words on white. There is no grey in the app: what is not black takes a little of the theme's colour. */
    static final int INK = 0xFF000000, TEXT = 0xFFFFFFFF;
    /** The highlight and what stands on it; a lighter tone of it for thin lines; and surfaces, from quiet to chosen. */
    static int HI, ON, ON_SOFT, LINE, FAINT, GLASS, CHOSEN, RAISED, BUTTON, SOFT, DIM;

    static final String[] THEMES = {"Purple", "Blue", "Teal", "Green", "Orange", "Red", "Pink", "White"};
    private static final int[] COLOURS = {0xFF7C3AED, 0xFF2563EB, 0xFF0F766E, 0xFF15803D, 0xFFC2410C, 0xFFC81E1E, 0xFFBE185D, 0xFFFFFFFF};
    static String theme;
    static { theme(THEMES[0]); }

    static int tone(int theme) { return COLOURS[theme]; }

    /** Pages made after this have the colours of that theme. */
    static void theme(String name) {
        int n = Math.max(0, java.util.Arrays.asList(THEMES).indexOf(name));
        boolean white = COLOURS[n] == TEXT;
        theme = THEMES[n];
        HI = COLOURS[n];
        ON = white ? INK : TEXT;
        ON_SOFT = alpha(ON, 0xCC);
        LINE = white ? TEXT : mix(HI, TEXT, 0.3f);
        // Quiet glass with only a breath of the colour, so that it goes with any picture; the colour itself is for what is chosen.
        int glass = mix(HI, TEXT, 0.4f);
        FAINT = alpha(glass, 0x1F);
        GLASS = alpha(glass, 0x33);
        CHOSEN = alpha(HI, white ? 0x47 : 0x99);
        RAISED = mix(INK, HI, white ? 0.1f : 0.22f);
        BUTTON = mix(INK, HI, white ? 0.18f : 0.4f);
        SOFT = mix(0xFFDEDEDE, HI, white ? 0 : 0.08f);
        DIM = mix(0xFFBDBDBD, HI, white ? 0 : 0.12f);
    }
    static int alpha(int colour, int a) { return colour & 0xFFFFFF | a << 24; }
    static int mix(int a, int b, float f) { return Color.rgb(Math.round(Color.red(a) + (Color.red(b) - Color.red(a)) * f), Math.round(Color.green(a) + (Color.green(b) - Color.green(a)) * f), Math.round(Color.blue(a) + (Color.blue(b) - Color.blue(a)) * f)); }

    /** Where pages start, right of the menu. */
    static final int LEFT = 156;

    final Context c;
    /** The colours behind channel logos. */
    final Logo logos;
    private final float scale;
    private final Typeface medium, semi, bold;
    Typeface face(int weight) { return weight >= 700 ? bold : weight >= 600 ? semi : medium; }

    Ui(Context c) {
        this.c = c;
        logos = new Logo(c);
        scale = c.getResources().getDisplayMetrics().widthPixels / 1920f;
        medium = Typeface.createFromAsset(c.getAssets(), "fonts/500.ttf");
        semi = Typeface.createFromAsset(c.getAssets(), "fonts/600.ttf");
        bold = Typeface.createFromAsset(c.getAssets(), "fonts/700.ttf");
    }

    int px(float v) { return Math.round(v * scale); }

    TextView text(CharSequence s, int size, int weight, int color) {
        TextView t = new TextView(c);
        t.setText(s);
        t.setTextSize(android.util.TypedValue.COMPLEX_UNIT_PX, size * scale);
        t.setTypeface(weight >= 700 ? bold : weight >= 600 ? semi : medium);
        t.setTextColor(color);
        t.setIncludeFontPadding(false);
        t.setTextDirection(View.TEXT_DIRECTION_LOCALE);           // an Arabic name does not push the line to the other side
        return t;
    }

    static void oneLine(TextView t) {
        t.setSingleLine(true);
        t.setEllipsize(TextUtils.TruncateAt.END);
    }

    /** Darkness that rises out of the lower edge and melts into the picture, with a breath of the card's own colour: for a name on a picture. */
    static GradientDrawable fade(int tone) {
        int c = mix(0xFF000000, tone | 0xFF000000, 0.10f);
        return new GradientDrawable(GradientDrawable.Orientation.TOP_BOTTOM, new int[]{alpha(c, 0), alpha(c, 38), alpha(c, 107), alpha(c, 173), alpha(c, 214), alpha(c, 232)});
    }

    /** How far something is: a thin round line that floats inside a card's lower edge. */
    static final class Bar extends View {
        private final android.graphics.Paint paint = new android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG);
        private float part;
        Bar(android.content.Context c) { super(c); }
        void part(float p) { part = Math.min(1, p); gone(this, p <= 0); invalidate(); }
        @Override protected void onDraw(android.graphics.Canvas c) {
            float w = getWidth(), h = getHeight(), r = h / 2;
            paint.setColor(0x59FFFFFF);
            c.drawRoundRect(0, 0, w, h, r, r, paint);
            paint.setColor(LINE);
            c.drawRoundRect(0, 0, Math.max(h, w * part), h, r, r, paint);
        }
    }

    GradientDrawable round(int color, int radius) {
        GradientDrawable g = new GradientDrawable();
        g.setColor(color);
        g.setCornerRadius(px(radius));
        return g;
    }

    ImageView icon(int res, int color) {
        ImageView i = new ImageView(c);
        i.setImageResource(res);
        i.setImageTintList(ColorStateList.valueOf(color));
        return i;
    }

    /** Rounded button: white with dark text while focused. */
    TextView pill(String label, int height, int size, int rest, int restText, Runnable press) {
        TextView t = text(label, size, 600, restText);
        t.setGravity(Gravity.CENTER);
        t.setPadding(px(height / 2f), 0, px(height / 2f), 0);
        t.setHeight(px(height));
        press(t);
        t.setBackground(round(rest, height / 2));
        t.setOnClickListener(v -> press.run());
        t.setOnFocusChangeListener((v, on) -> {
            t.setBackground(round(on ? HI : rest, height / 2));
            t.setTextColor(on ? ON : restText);
            leadTone(t, on ? ON : restText);
        });
        return t;
    }

    /** An icon in front of the words of a text or a field. */
    void lead(TextView t, int icon, int size, int gap, int tone) {
        android.graphics.drawable.Drawable d = c.getDrawable(icon).mutate();
        d.setBounds(0, 0, px(size), px(size));
        d.setTint(tone);
        t.setCompoundDrawables(d, null, null, null);
        t.setCompoundDrawablePadding(px(gap));
    }
    /** The same behind the words. */
    void trail(TextView t, int icon, int size, int gap, int tone) {
        android.graphics.drawable.Drawable d = c.getDrawable(icon).mutate();
        d.setBounds(0, 0, px(size), px(size));
        d.setTint(tone);
        t.setCompoundDrawables(null, null, d, null);
        t.setCompoundDrawablePadding(px(gap));
    }
    static void leadTone(TextView t, int tone) { if (t.getCompoundDrawables()[0] != null) t.getCompoundDrawables()[0].setTint(tone); }

    /** Focusable, without Android's own grey focus box. */
    static void press(View v) {
        v.setFocusable(true);
        v.setClickable(true);
        if (android.os.Build.VERSION.SDK_INT >= 26) v.setDefaultFocusHighlightEnabled(false);
    }

    LinearLayout column() {
        LinearLayout l = new LinearLayout(c);
        l.setOrientation(LinearLayout.VERTICAL);
        l.setClipChildren(false);
        l.setClipToPadding(false);
        return l;
    }

    LinearLayout line() {
        LinearLayout l = new LinearLayout(c);
        l.setGravity(Gravity.CENTER_VERTICAL);
        l.setClipChildren(false);
        l.setClipToPadding(false);
        return l;
    }

    LinearLayout.LayoutParams lp(int w, int h, int left, int top) {
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(w > 0 ? px(w) : w, h > 0 ? px(h) : h);
        p.leftMargin = px(left);
        p.topMargin = px(top);
        return p;
    }

    /** Left and right stop at the ends of a row instead of jumping to another one. */
    static void closeEnds(LinearLayout row) {
        View first = null, last = null;
        for (int i = 0; i < row.getChildCount(); i++) {
            View v = row.getChildAt(i);
            if (!v.isFocusable()) continue;
            if (v.getId() == View.NO_ID) v.setId(View.generateViewId());
            if (first == null) first = v;
            last = v;
        }
        if (first == null) return;
        first.setNextFocusLeftId(first.getId());
        last.setNextFocusRightId(last.getId());
    }

    static void gone(View v, boolean gone) { v.setVisibility(gone ? View.GONE : View.VISIBLE); }

    // ---- each site has a colour that takes over the screen while it is highlighted

    static int tone(String url) {
        String h = Store.host(url);
        if (h.endsWith("youtube.com")) return 0xFFB3283A;
        if (h.endsWith("tubitv.com")) return 0xFF7A3FD0;
        if (h.endsWith("pluto.tv")) return 0xFF1F7396;
        if (h.endsWith("archive.org")) return 0xFF7D7130;
        int[] t = {0xFF2F7D68, 0xFFA8502E, 0xFF3F5FB5, 0xFF9A3F78, 0xFF5B7A33, 0xFF6A58B8, 0xFF9A6B22, 0xFF2D7A8C};
        return t[(h.hashCode() & 0x7fffffff) % t.length];
    }

    private static int shade(int tone, float value) {
        float[] v = new float[3];
        Color.colorToHSV(tone, v);
        v[2] = value;
        return Color.HSVToColor(v);
    }

    /** White or dark text, whichever reads better on a brand colour. */
    static int on(int tone) {
        double l = 0.2126 * lin(Color.red(tone)) + 0.7152 * lin(Color.green(tone)) + 0.0722 * lin(Color.blue(tone));
        return 1.05 / (l + 0.05) >= 3 ? Color.WHITE : INK;
    }

    private static double lin(int c) { return Math.pow(c / 255.0, 2.2); }

    /** A colour as light on a black page: clear, but never so bright that words are lost. */
    static int shine(int tone) { return shade(tone, 0.44f); }
    static int panel(int tone) { return tone == BUTTON ? RAISED : shade(tone, 0.36f); }

    // ---- pieces the TV screens share

    /** A source's own logo, or 0. Rotten Tomatoes has a whole tomato from 60 % and a splat below. */
    static int logo(String from, String mark) {
        switch (from) {
            case "Rotten Tomatoes": { String n = mark.replaceAll("\\D", ""); return !n.isEmpty() && Integer.parseInt(n) < 60 ? R.drawable.logo_rotten : R.drawable.logo_fresh; }
            case "IMDb": return R.drawable.logo_imdb;
            case "Metacritic": return R.drawable.logo_metacritic;
            case "TMDB": return R.drawable.logo_tmdb;
            case "Trakt": return R.drawable.logo_trakt;
            case "TVmaze": return R.drawable.logo_tvmaze;
            default: return 0;
        }
    }

    /** The logo at a height, or the name where there is none. */
    View source(String from, String mark, int height) {
        int id = logo(from, mark);
        if (id == 0) return text(from, Math.round(height * 0.72f), 600, SOFT);
        ImageView i = new ImageView(c);
        i.setImageResource(id);
        i.setAdjustViewBounds(true);
        i.setScaleType(ImageView.ScaleType.FIT_START);
        i.setContentDescription(from);
        i.setLayoutParams(new LinearLayout.LayoutParams(-2, px(height)));
        return i;
    }

    /** Fills a line with marks: logo, then the mark. */
    void marks(LinearLayout l, java.util.Map<String, String> all, int most, int height) {
        l.removeAllViews();
        int n = 0;
        for (java.util.Map.Entry<String, String> m : all.entrySet()) {
            if (n++ == most) break;
            View s = source(m.getKey(), m.getValue(), height);
            l.addView(s, lp(-2, logo(m.getKey(), m.getValue()) == 0 ? -2 : height, n == 1 ? 0 : 30, 0));
            l.addView(text(m.getValue(), Math.round(height * 0.82f), 700, TEXT), lp(-2, -2, 10, 0));
        }
    }

    /** A short word in a thin frame: "4K", "PG-13". */
    TextView chip(String s) {
        TextView t = text(s, 24, 700, TEXT);
        GradientDrawable g = round(0, 8);
        g.setStroke(px(2), 0x99FFFFFF);
        t.setBackground(g);
        t.setPadding(px(10), px(3), px(10), px(3));
        return t;
    }

    /** A pill with an icon in front of its words. */
    LinearLayout button(String label, int icon, int height, int rest, Runnable press) {
        LinearLayout l = line();
        press(l);
        l.setGravity(Gravity.CENTER);
        l.setPadding(px(height * 0.4f), 0, px(height * 0.44f), 0);
        l.setMinimumHeight(px(height));
        ImageView i = icon == 0 ? null : icon(icon, TEXT);
        if (i != null) l.addView(i, lp(28, 28, 0, 0));
        TextView t = text(label, height > 60 ? 28 : 26, 600, TEXT);
        oneLine(t);
        l.addView(t, lp(-2, -2, i == null ? 0 : 16, 0));
        l.setBackground(round(rest, height / 2));
        l.setContentDescription(label);
        l.setOnClickListener(v -> press.run());
        l.setOnFocusChangeListener((v, on) -> {
            l.setBackground(round(on ? HI : rest, height / 2));
            t.setTextColor(on ? ON : TEXT);
            if (i != null) i.setImageTintList(ColorStateList.valueOf(on ? ON : TEXT));
        });
        return l;
    }

    /** Only an icon; its name shows beside it while highlighted. */
    LinearLayout tool(String label, int icon, int height, int rest, Runnable press) {
        LinearLayout l = button(label, icon, height, rest, press);
        View words = l.getChildAt(1);
        words.setVisibility(View.GONE);
        l.setMinimumWidth(px(height));
        l.setPadding(px((height - 32) / 2f), 0, px((height - 32) / 2f), 0);
        l.getChildAt(0).setLayoutParams(lp(32, 32, 0, 0));
        View.OnFocusChangeListener had = l.getOnFocusChangeListener();
        l.setOnFocusChangeListener((v, on) -> { had.onFocusChange(v, on); words.setVisibility(on ? View.VISIBLE : View.GONE); });
        return l;
    }

    /** An icon of the player: straight on the picture, and dark on a white round while highlighted. The player shows its name. */
    ImageView dot(String label, int icon, int size, Runnable press) {
        ImageView i = icon(icon, TEXT);
        press(i);
        int in = px((size - 38) / 2f);
        i.setPadding(in, in, in, in);
        i.setContentDescription(label);
        i.setOnClickListener(v -> press.run());
        i.setOnFocusChangeListener((v, on) -> { i.setBackground(on ? round(TEXT, size / 2) : null); i.setImageTintList(ColorStateList.valueOf(on ? INK : TEXT)); });
        return i;
    }

    /** On or off, drawn as a switch that slides. */
    static final class Switch extends View {
        private final android.graphics.Paint p = new android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG);
        private boolean on, lit;
        private float at;
        Switch(Context c, boolean on) { super(c); this.on = on; at = on ? 1 : 0; }
        void lit(boolean l) { lit = l; invalidate(); }
        void set(boolean to) {
            on = to;
            android.animation.ValueAnimator a = android.animation.ValueAnimator.ofFloat(at, on ? 1 : 0);
            a.setDuration(150);
            a.addUpdateListener(x -> { at = (float) x.getAnimatedValue(); invalidate(); });
            a.start();
        }
        private static int blend(int a, int b, float f) { return (int) new android.animation.ArgbEvaluator().evaluate(f, a, b); }
        @Override protected void onDraw(android.graphics.Canvas c) {
            float h = getHeight(), w = getWidth(), r = h / 2, knob = r * 0.74f;
            p.setColor(blend(lit ? alpha(ON, 0x4D) : 0x38FFFFFF, lit ? ON : LINE, at));
            c.drawRoundRect(0, 0, w, h, r, r, p);
            p.setColor(blend(lit ? ON : SOFT, lit ? HI : Ui.on(LINE), at));
            c.drawCircle(r + (w - h) * at, r, knob, p);
        }
    }

    /** A letter on a colour, for things without a picture. */
    TextView letter(String name, int size) {
        TextView t = text(first(name), Math.round(size * 0.5f), 700, on(toneOf(name)));
        t.setGravity(Gravity.CENTER);
        t.setBackground(round(toneOf(name), Math.round(size * 0.2f)));
        return t;
    }

    static String first(String name) {
        for (int i = 0; i < name.length(); i++) if (Character.isLetterOrDigit(name.charAt(i))) return name.substring(i, i + 1).toUpperCase(java.util.Locale.ROOT);
        return "?";
    }

    private static final int[] TONES = {0xFF1E3A6E, 0xFF6B1722, 0xFF155E63, 0xFF7A4A1E, 0xFF3E2A63, 0xFF2F5D3A, 0xFF35507E, 0xFF8A3B2A, 0xFF5A6121, 0xFF6A2E5B, 0xFF1F7A5A, 0xFF2B5AA0};

    /** Always the same colour for the same name. */
    static int toneOf(String name) { return TONES[(name.hashCode() * 31 >>> 7) % TONES.length]; }

    private final java.util.Map<String, Integer> learned = new java.util.HashMap<>();
    void learn(String url, android.graphics.Bitmap b) {
        if (url == null || learned.containsKey(url)) return;
        learned.put(url, Brands.colour(b, ""));
    }
    /** The main colour of a picture that was shown before, or one made from the name. */
    int tone(String name, String url) { Integer t = url == null ? null : learned.get(url); return t == null ? toneOf(name) : t; }

    TextView title(String s, int size) {
        TextView t = text(s, size, 700, TEXT);
        t.setLetterSpacing(-0.025f);
        return t;
    }

    FrameLayout.LayoutParams at(int left, int top, int w, int h) {
        FrameLayout.LayoutParams p = new FrameLayout.LayoutParams(w > 0 ? px(w) : w, h > 0 ? px(h) : h);
        p.leftMargin = px(left);
        p.topMargin = px(top);
        return p;
    }

    /** Scrolls so the highlighted thing stays clear of the edges. */
    /** Keeps scrolled things inside the view’s own box. */
    static void clip(View v) { v.setOutlineProvider(android.view.ViewOutlineProvider.BOUNDS); v.setClipToOutline(true); }

    ScrollView scroller(int edge) {
        ScrollView s = new ScrollView(c) {
            @Override protected int computeScrollDeltaToGetChildRectOnScreen(android.graphics.Rect r) {
                int e = px(edge), y = getScrollY(), max = Math.max(0, getChildAt(0).getHeight() + getPaddingBottom() - getHeight());
                int to = r.bottom + e > y + getHeight() ? r.bottom + e - getHeight() : r.top - e < y ? r.top - e : y;
                return Math.max(0, Math.min(max, to)) - y;
            }
        };
        s.setFocusable(false);
        s.setVerticalScrollBarEnabled(false);
        s.setClipChildren(false);
        return s;
    }

    HorizontalScrollView strip(int edge) {
        HorizontalScrollView s = new HorizontalScrollView(c) {
            @Override protected int computeScrollDeltaToGetChildRectOnScreen(android.graphics.Rect r) {
                int e = px(edge), x = getScrollX(), max = Math.max(0, getChildAt(0).getWidth() + getPaddingLeft() + getPaddingRight() - getWidth());
                int to = r.right + e > x + getWidth() ? r.right + e - getWidth() : r.left - e < x ? r.left - e : x;
                return Math.max(0, Math.min(max, to)) - x;
            }
        };
        s.setFocusable(false);
        s.setHorizontalScrollBarEnabled(false);
        s.setClipChildren(false);
        s.setClipToPadding(false);
        return s;
    }
}
