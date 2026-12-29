package dev.couch.browser;

import android.content.Context;
import android.view.View;
import android.view.ViewGroup;

/** Puts children side by side and starts a new line when there is no room. */
final class Flow extends ViewGroup {
    private final int across, down;
    Flow(Context c, int across, int down) { super(c); this.across = across; this.down = down; setClipChildren(false); }

    private int run(int width, boolean place) {
        int x = 0, y = 0, tall = 0;
        for (int i = 0; i < getChildCount(); i++) {
            View v = getChildAt(i);
            if (x > 0 && x + v.getMeasuredWidth() > width) { x = 0; y += tall + down; tall = 0; }
            if (place) v.layout(x, y, x + v.getMeasuredWidth(), y + v.getMeasuredHeight());
            x += v.getMeasuredWidth() + across;
            tall = Math.max(tall, v.getMeasuredHeight());
        }
        return y + tall;
    }

    @Override protected void onMeasure(int w, int h) {
        int width = MeasureSpec.getSize(w);
        for (int i = 0; i < getChildCount(); i++) getChildAt(i).measure(MeasureSpec.makeMeasureSpec(width, MeasureSpec.AT_MOST), MeasureSpec.UNSPECIFIED);
        setMeasuredDimension(width, run(width, false));
    }

    @Override protected void onLayout(boolean changed, int l, int t, int r, int b) { run(r - l, true); }
}
