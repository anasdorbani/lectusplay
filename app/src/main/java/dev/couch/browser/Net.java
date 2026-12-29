package dev.couch.browser;

import android.content.Context;
import android.net.ConnectivityManager;
import android.net.LinkAddress;
import android.net.LinkProperties;
import android.net.Network;
import android.net.NetworkCapabilities;
import android.net.NetworkRequest;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;

import java.util.ArrayList;
import java.util.List;
import java.util.TreeSet;

/** Notices when the way to the internet changes: other Wi-Fi, or a VPN that goes on, off or to another place. It only looks; it never touches the VPN. */
final class Net {
    interface Watcher {
        /** Moved: everything open belongs to the old way and is dropped already. Not moved: the way there is was found to work just now. */
        void net(boolean moved);
    }

    static final long SOON = 180000;
    static long now() { return System.nanoTime() / 1000000; }
    /** False while there is no internet at all. */
    static volatile boolean online = true;
    /** Goes up by one with each change. */
    static volatile int turn;
    private static volatile long at = -SOON;
    private static volatile String seen, used;               // the way there is now, and the one everything was opened over
    private static boolean works;
    private static ConnectivityManager cm;
    private static final Handler main = new Handler(Looper.getMainLooper());
    private static final List<Watcher> watchers = new ArrayList<>();

    private static final ConnectivityManager.NetworkCallback ear = new ConnectivityManager.NetworkCallback() {
        private void later() { main.post(Net::look); }
        @Override public void onAvailable(Network n) { later(); }
        @Override public void onLost(Network n) { later(); }
        @Override public void onCapabilitiesChanged(Network n, NetworkCapabilities c) { later(); }
        @Override public void onLinkPropertiesChanged(Network n, LinkProperties l) { later(); }
        @Override public void onBlockedStatusChanged(Network n, boolean blocked) { later(); }
    };

    /** Android tells about changes only while somebody watches; what changed before that is noticed here at once. */
    static void on(Context c, Watcher w) {
        if (Looper.myLooper() != Looper.getMainLooper()) { main.post(() -> on(c, w)); return; }
        if (watchers.contains(w)) return;
        watchers.add(w);
        if (watchers.size() > 1) return;
        cm = (ConnectivityManager) c.getApplicationContext().getSystemService(Context.CONNECTIVITY_SERVICE);
        look();
        settle();
        try {
            if (Build.VERSION.SDK_INT >= 24) cm.registerDefaultNetworkCallback(ear);
            else cm.registerNetworkCallback(new NetworkRequest.Builder().addCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET).removeCapability(NetworkCapabilities.NET_CAPABILITY_NOT_VPN).build(), ear);
        } catch (RuntimeException e) { Tv.log("cannot watch the network", e); }
    }

    /** Android lets nothing from the home network reach an app whose whole traffic goes through a VPN, so a phone cannot open a page here. */
    static boolean shut(Context c) {
        if (Build.VERSION.SDK_INT < 29) return false;
        try {
            ConnectivityManager m = (ConnectivityManager) c.getApplicationContext().getSystemService(Context.CONNECTIVITY_SERVICE);
            Network n = m.getActiveNetwork();
            NetworkCapabilities k = n == null ? null : m.getNetworkCapabilities(n);
            LinkProperties l = n == null ? null : m.getLinkProperties(n);
            if (k == null || l == null || !k.hasTransport(NetworkCapabilities.TRANSPORT_VPN)) return false;
            for (android.net.RouteInfo r : l.getRoutes()) if (r.isDefaultRoute() && r.getDestination().getAddress() instanceof java.net.Inet4Address) return true;
        } catch (RuntimeException ignored) { }
        return false;
    }

    /** Such as "Wi-Fi, good signal, through a VPN". */
    @SuppressWarnings("deprecation") static String path(Context c) {
        try {
            ConnectivityManager m = (ConnectivityManager) c.getApplicationContext().getSystemService(Context.CONNECTIVITY_SERVICE);
            String at = null;
            boolean vpn = false;
            for (Network n : m.getAllNetworks()) {
                NetworkCapabilities k = m.getNetworkCapabilities(n);
                if (k == null) continue;
                if (k.hasTransport(NetworkCapabilities.TRANSPORT_VPN)) { vpn = true; continue; }
                if (!k.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)) continue;
                if (k.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET)) at = "Cable";
                else if (k.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) && at == null) {
                    int s = Build.VERSION.SDK_INT >= 29 ? k.getSignalStrength() : Integer.MIN_VALUE;
                    at = "Wi-Fi" + (s >= 0 || s < -120 ? "" : s >= -60 ? ", good signal" : s >= -72 ? ", fair signal" : ", weak signal");
                }
            }
            return at == null ? "None" : at + (vpn ? ", through a VPN" : "");
        } catch (RuntimeException e) { return "Unknown"; }
    }

    static void off(Watcher w) {
        if (Looper.myLooper() != Looper.getMainLooper()) { main.post(() -> off(w)); return; }
        if (!watchers.remove(w) || !watchers.isEmpty()) return;
        try { cm.unregisterNetworkCallback(ear); } catch (RuntimeException ignored) { }
        main.removeCallbacks(settle);
    }

    private static void look() {
        if (cm == null) return;
        String now;
        boolean ok = false;
        try {
            Network n = cm.getActiveNetwork();
            NetworkCapabilities c = n == null ? null : cm.getNetworkCapabilities(n);
            LinkProperties l = n == null ? null : cm.getLinkProperties(n);
            // One without an address is on its way out, or not up yet.
            now = l == null || l.getLinkAddresses().isEmpty() ? "" : way(n.toString(), c != null && c.hasTransport(NetworkCapabilities.TRANSPORT_VPN), l);
            ok = c != null && c.hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED);
        } catch (RuntimeException e) { return; }                  // the system is busy with it; it tells again
        if (!now.equals(seen)) {
            seen = now;
            at = used == null ? at : Net.now();
            main.removeCallbacks(settle);
            main.postDelayed(settle, 700);                       // a VPN coming up reports several times
        } else if (ok && !works && now.equals(used)) for (Watcher w : new ArrayList<>(watchers)) w.net(false);
        works = ok;
    }

    /** What tells one way from another. Home networks change their IPv6 addresses all day, so those only count inside a VPN. */
    static String way(String network, boolean vpn, LinkProperties l) {
        TreeSet<String> s = new TreeSet<>();
        for (LinkAddress a : l.getLinkAddresses()) if (vpn || a.getAddress() instanceof java.net.Inet4Address) s.add(a.toString());
        if (vpn) for (java.net.InetAddress a : l.getDnsServers()) s.add("dns " + a.getHostAddress());
        return network + (vpn ? " vpn " : " ") + l.getInterfaceName() + s;
    }

    private static final Runnable settle = Net::settle;
    private static void settle() {
        main.removeCallbacks(settle);
        if (seen == null || seen.equals(used)) return;
        boolean first = used == null;
        used = seen;
        online = !used.isEmpty();
        if (first) return;
        turn++;
        Tv.log("net: " + (online ? used : "none"), null);
        Http.dropBefore(at);
        for (Watcher w : new ArrayList<>(watchers)) w.net(true);
    }

    /** After a change, connections are given up sooner and refusals are not believed at once. */
    static boolean recent() { return !online || Net.now() - at < SOON; }
    static long changed() { return at; }

    /** For work that failed, off the main thread: whether the network changed under it. Returns when there is one again, or after a minute. */
    static boolean moved(int since) {
        try {
            if (turn == since && used != null) Thread.sleep(400);                                // the failure is often known before the change
            for (int i = 0; i < 20 && turn == since && seen != null && !seen.equals(used); i++) Thread.sleep(250);
            if (turn == since) return false;
            for (int i = 0; i < 240 && !online; i++) Thread.sleep(250);
            return online;
        } catch (InterruptedException e) { Thread.currentThread().interrupt(); return false; }
    }

    // ---------------------------------------------------------------- the service still counting the old connection

    /** Seconds before try n, the first being 1. */
    static int pause(int n) { return n >= 5 ? 10 : 1 << Math.max(0, n - 1); }

    /** Answers that services give when all screens are in use. The same ones can also mean "no", which only the service itself can tell. */
    static boolean refused(int code) {
        switch (code) {
            case 401: case 403: case 405: case 406: case 429: case 456: case 458: case 461: case 509: return true;
            default: return false;
        }
    }

    /**
     * A service was seen to count a connection for 5 minutes after it was closed, and properly closed. As long as
     * the VPN stays as it is, the next stream gets in; after the VPN connects anew, even to the same place, every try is refused until then.
     */
    static final long FREE = 300000, KEPT = 360000;

    /** Answers that say nothing but "too many connections". */
    static boolean crowded(int code) { return code == 429 || code == 458 || code == 509; }

    /** How long after the last connection was closed an answer can still be about that one, in ms. */
    static long lasts(int code) { return crowded(code) ? KEPT : 60000; }

    /** 1 the connections are all in use, 0 there is one free, -1 the service does not say. */
    static int busy(int used, int allowed) { return allowed <= 0 ? -1 : used >= allowed ? 1 : 0; }
}
