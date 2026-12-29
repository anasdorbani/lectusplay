package dev.couch.browser;

import android.annotation.SuppressLint;
import android.content.Context;
import android.graphics.Color;
import android.text.Editable;
import android.text.InputType;
import android.text.TextWatcher;
import android.view.KeyEvent;
import android.view.View;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputMethodManager;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

/** The words being searched and the ways to write them: the keys here, the phone, and the TV's own keyboard with voice. 440 wide. */
@SuppressLint("ViewConstructor")
final class Typing extends FrameLayout {
    interface Says {
        void changed(String words);
        /** Written: on to what was found. */
        void done();
        PhonePage.Want want(PhonePage.Typed typed);
        void typed(String words, boolean send);
    }
    /** A page the phone can write on. */
    interface Asks { String label(); String words(); void typed(String words, boolean send); }

    private static final int KEY = 66, SIDE = 74;
    private final MainActivity app;
    private final Ui ui;
    private final Says says;
    private final EditText field;
    private final LinearLayout keys;
    private final ImageView clear;
    private View firstKey, toKeys;
    /** The QR code, in place of the keyboard. */
    private LinearLayout phone;
    private ConnectScreen.Card card;
    private String query = "";

    /** web: also the signs of an address. */
    Typing(MainActivity app, String ask, boolean web, Says says) {
        super(app);
        this.app = app;
        this.says = says;
        ui = app.ui;
        setClipChildren(false);
        field = new EditText(app);
        field.setTypeface(ui.text("", 1, 600, 0).getTypeface());
        field.setTextSize(android.util.TypedValue.COMPLEX_UNIT_PX, ui.px(34));
        field.setTextColor(Color.WHITE);
        field.setHintTextColor(Ui.DIM);
        field.setHint(ask);
        field.setSingleLine(true);
        field.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI);
        field.setImeOptions(EditorInfo.IME_ACTION_DONE | EditorInfo.IME_FLAG_NO_EXTRACT_UI);
        field.setPadding(ui.px(30), 0, ui.px(84), 0);
        field.setBackground(ui.round(Ui.GLASS, 20));
        field.setFocusable(false);
        field.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s, int a, int b, int c) { }
            @Override public void onTextChanged(CharSequence s, int a, int b, int c) { }
            @Override public void afterTextChanged(Editable e) { if (!e.toString().equals(query)) { query = e.toString(); clearable(); if (card != null) card.want.text = query; says.changed(query); } }
        });
        field.setOnEditorActionListener((v, action, key) -> { if (key == null || key.getAction() == KeyEvent.ACTION_DOWN) { ime(false); field.setFocusable(false); says.done(); } return true; });
        addView(field, ui.at(0, 0, 440, 92));
        clear = tool("Clear", R.drawable.ic_remove, () -> set(""));
        clear.setBackground(null);
        View.OnFocusChangeListener lit = clear.getOnFocusChangeListener();
        clear.setOnFocusChangeListener((v, on) -> { lit.onFocusChange(v, on); if (!on) v.setBackground(null); });
        clear.setVisibility(INVISIBLE);
        addView(clear, ui.at(368, 16, 60, 60));
        keys = ui.column();
        addView(keys, ui.at(0, 116, 440, -2));
        // Letters at the left, delete and space at their right, two rows tall each: one press from the last letter of any row, and back to it.
        LinearLayout board = ui.line(), letters = ui.column(), side = ui.column(), row = null;
        board.setGravity(android.view.Gravity.TOP);
        java.util.List<View> ends = new java.util.ArrayList<>();
        String all = "abcdefghijklmnopqrstuvwxyz0123456789";
        for (int i = 0; i < all.length(); i++) {
            if (i % 6 == 0) letters.addView(row = ui.line(), ui.lp(-1, KEY, 0, i == 0 ? 0 : 7));
            String c = all.substring(i, i + 1);
            View k = key(row, c, 1, i % 6 == 0, () -> type(c));
            if (firstKey == null) firstKey = k;
            if (i % 6 == 5) ends.add(k);
        }
        View delete = tool("Delete", R.drawable.ic_erase, this::erase);
        delete.setOnLongClickListener(v -> { set(""); return true; });
        delete.setId(View.generateViewId());
        side.addView(delete, ui.lp(SIDE, 2 * KEY + 7, 0, 0));
        View space = tool("Space", R.drawable.ic_space, () -> type(" "));
        space.setId(View.generateViewId());
        for (int i = ends.size() - 1; i >= 0; i--) {
            View k = ends.get(i), to = i < 2 ? delete : space;
            k.setId(View.generateViewId());
            k.setNextFocusRightId(to.getId());
            if (i == 0 || i == 2) to.setNextFocusLeftId(k.getId());
            View.OnFocusChangeListener lit2 = k.getOnFocusChangeListener();
            k.setOnFocusChangeListener((v, on) -> { lit2.onFocusChange(v, on); if (on) to.setNextFocusLeftId(k.getId()); });
        }
        side.addView(space, ui.lp(SIDE, 2 * KEY + 7, 0, 7));
        board.addView(letters, ui.lp(440 - SIDE - 8, -2, 0, 0));
        board.addView(side, ui.lp(SIDE, -2, 8, 0));
        keys.addView(board, ui.lp(-1, -2, 0, 16));
        if (web) {
            keys.addView(row = ui.line(), ui.lp(-1, KEY, 0, 7));
            for (String c : new String[]{".", "-", "/", ".com"}) key(row, c, c.length() > 1 ? 2.2f : 1, c.equals("."), () -> type(c));
        }
        // The two quicker ways come first, right under the words.
        View byPhone = ui.button("Phone", R.drawable.ic_phone, 62, Ui.GLASS, () -> phone(true)), byVoice = ui.button("Voice", R.drawable.ic_mic, 62, Ui.GLASS, () -> { field.setFocusable(true); field.setFocusableInTouchMode(true); field.requestFocus(); field.setSelection(field.length()); ime(true); });
        byPhone.setContentDescription("Type on your phone");
        byVoice.setContentDescription("Keyboard and voice");
        keys.addView(row = ui.line(), 0, ui.lp(-1, 62, 0, 0));
        LinearLayout.LayoutParams left = new LinearLayout.LayoutParams(0, ui.px(62), 1), right = new LinearLayout.LayoutParams(0, ui.px(62), 1);
        right.leftMargin = ui.px(8);
        row.addView(byPhone, left);
        row.addView(byVoice, right);
    }

    void hint(String s) { field.setHint(s); }
    String words() { return query; }
    void focusFirst() { (phoning() ? toKeys : firstKey).requestFocus(); }

    private void phone(boolean on) {
        if (on && phone == null) {
            phone = ui.column();
            card = new ConnectScreen.Card(app, says.want(says::typed), 404, false);
            card.stay = true;                                       // the phone keeps working beside the keyboard here
            phone.addView(card, ui.lp(-1, -2, 18, 0));
            toKeys = ui.button("Use the keyboard here", 0, 62, Ui.GLASS, () -> phone(false));
            phone.addView(toKeys, ui.lp(-1, 62, 0, 20));
        }
        if (on) {
            card.want.text = query;
            removeView(keys);
            addView(phone, ui.at(0, 116, 440, -2));
            toKeys.requestFocus();
        } else {
            removeView(phone);
            addView(keys);
            firstKey.requestFocus();
        }
    }

    @Override protected void onWindowVisibilityChanged(int v) {
        super.onWindowVisibilityChanged(v);
        if (card == null) return;
        if (v != VISIBLE) app.phoneGone(card); else app.phoneFor(card);
    }

    boolean phoning() { return phone != null && phone.getParent() != null; }

    /** The X in the bar is there while there is something to clear. */
    private void clearable() {
        if (query.isEmpty() && clear.isFocused()) focusFirst();
        clear.setVisibility(query.isEmpty() ? INVISIBLE : VISIBLE);
    }

    private ImageView tool(String name, int icon, Runnable r) {
        ImageView t = ui.icon(icon, Ui.TEXT);
        t.setScaleType(ImageView.ScaleType.FIT_CENTER);
        int p = ui.px(14);
        t.setPadding(p, p, p, p);
        t.setContentDescription(name);
        Ui.press(t);
        t.setBackground(ui.round(Ui.GLASS, 14));
        t.setOnFocusChangeListener((v, on) -> { t.setBackground(ui.round(on ? Ui.HI : Ui.GLASS, 14)); t.setImageTintList(android.content.res.ColorStateList.valueOf(on ? Ui.ON : Ui.TEXT)); });
        t.setOnClickListener(v -> r.run());
        return t;
    }

    private View key(LinearLayout row, String c, float weight, boolean first, Runnable r) {
        TextView t = ui.text(c, 30, 600, Ui.TEXT);
        t.setGravity(android.view.Gravity.CENTER);
        Ui.press(t);
        t.setBackground(ui.round(Ui.GLASS, 14));
        t.setOnFocusChangeListener((v, on) -> { t.setBackground(ui.round(on ? Ui.HI : Ui.GLASS, 14)); t.setTextColor(on ? Ui.ON : Ui.TEXT); });
        t.setOnClickListener(v -> r.run());
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(0, ui.px(KEY), weight);
        p.leftMargin = first ? 0 : ui.px(8);
        row.addView(t, p);
        return t;
    }

    void type(String c) { set(query + c); }
    private void erase() { if (!query.isEmpty()) set(query.substring(0, query.length() - 1)); }
    void set(String s) { field.setText(s); field.setSelection(field.length()); }

    /** Letters from a real keyboard, and the remote's own keys as space and delete. */
    boolean key(KeyEvent e) {
        if (field.isFocused()) return false;
        boolean down = e.getAction() == KeyEvent.ACTION_DOWN;
        int k = e.getKeyCode();
        if (k == KeyEvent.KEYCODE_DEL) { if (down) erase(); return true; }
        if (k == KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE) { if (down && e.getRepeatCount() == 0) type(" "); return true; }
        if (k == KeyEvent.KEYCODE_MEDIA_REWIND) { if (down) erase(); return true; }
        int c = e.getUnicodeChar();
        if (c > 31 && !e.isCtrlPressed() && k != KeyEvent.KEYCODE_ENTER) { if (down) type(new String(Character.toChars(c))); return true; }
        return false;
    }

    /** One step back in here; false when there is none. */
    boolean back() { if (field.isFocused()) { ime(false); field.setFocusable(false); firstKey.requestFocus(); return true; } if (phoning()) { phone(false); return true; } return false; }

    void ime(boolean on) {
        InputMethodManager m = (InputMethodManager) getContext().getSystemService(Context.INPUT_METHOD_SERVICE);
        if (on) field.postDelayed(() -> m.showSoftInput(field, 0), 100); else m.hideSoftInputFromWindow(getWindowToken(), 0);
    }
}
