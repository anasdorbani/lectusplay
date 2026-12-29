package dev.couch.browser;

import android.view.KeyEvent;

/** What every full-screen page can do. */
interface Screen {
    void focusFirst();
    /** Sees each key before the views do. True means it was handled. */
    default boolean key(KeyEvent e) { return false; }
    /** True when Back was used up inside the screen. */
    default boolean back() { return false; }
    /** On top again, after another screen was closed. */
    default void again() { }
    default void closed() { }
}
