package dev.couch.browser;

import org.json.JSONException;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.HashSet;
import java.util.List;
import java.util.Set;

/** How this person put the groups of Live TV, or the categories of the service: their order, names of one's own, and those that are left out. As apps/lectusplay/lib/group_book.dart. */
final class GroupBook {
    private final Tv tv;
    private final String key;
    GroupBook(Tv tv, boolean inside) { this.tv = tv; key = (inside ? "cats" : "groups"); }

    private String at(String what) { return key + what + ":" + tv.who(); }
    private List<String> list(String what) { List<String> l = new ArrayList<>(); for (String s : tv.set(at(what), "").split("\n")) if (!s.isEmpty()) l.add(s); return l; }
    private JSONObject names() { try { return new JSONObject(tv.set(at("names"), "{}")); } catch (JSONException e) { return new JSONObject(); } }

    List<String> off() { return list("off"); }
    String name(String g) { return names().optString(g, g); }
    boolean changed() { for (String s : new String[]{"", "off", "names"}) if (!tv.set(at(s), "").isEmpty()) return true; return false; }
    void put(List<String> order) { tv.keep(at(""), String.join("\n", order)); }
    void turn(String g, boolean show) { List<String> l = off(); l.remove(g); if (!show) l.add(g); tv.keep(at("off"), String.join("\n", l)); }
    /** Nothing, or what the service says, is its name again. */
    void rename(String g, String to) { JSONObject o = names(); String n = to.trim(); try { if (n.isEmpty() || n.equals(g)) o.remove(g); else o.put(g, n); } catch (JSONException e) { return; } tv.keep(at("names"), o.length() == 0 ? "" : o.toString()); }
    void clear() { for (String s : new String[]{"", "off", "names"}) tv.keep(at(s), ""); }

    /** In this person's order; those that are new stand behind the one that the service has before them. */
    List<String> sorted(List<String> l) {
        List<String> all = new ArrayList<>();
        Set<String> there = new HashSet<>(l);
        for (String g : list("")) if (there.contains(g) && !all.contains(g)) all.add(g);
        if (all.isEmpty()) return new ArrayList<>(l);
        for (int i = 0; i < l.size(); i++) if (!all.contains(l.get(i))) all.add(i == 0 ? 0 : all.indexOf(l.get(i - 1)) + 1, l.get(i));
        return all;
    }
    List<String> shown(List<String> l) { List<String> all = sorted(l); all.removeAll(off()); return all; }

    /** What can be done with one of them. `all` are those that are shown, in their order. */
    void menu(MainActivity app, String g, String called, List<String> all, boolean hides, Runnable then) {
        List<SidePanel.Item> l = new ArrayList<>();
        final List<String> order = new ArrayList<>(all);
        final int i = order.indexOf(g);
        if (i > 0) l.add(new SidePanel.Item("Move up", R.drawable.ic_up, null, () -> { Collections.swap(order, i, i - 1); put(order); then.run(); menu(app, g, called, order, hides, then); }));
        if (i >= 0 && i + 1 < order.size()) l.add(new SidePanel.Item("Move down", R.drawable.ic_down, null, () -> { Collections.swap(order, i, i + 1); put(order); then.run(); menu(app, g, called, order, hides, then); }));
        if (i > 1) l.add(new SidePanel.Item("Move to the top", R.drawable.ic_order, null, () -> { order.remove(g); order.add(0, g); put(order); then.run(); }));
        l.add(new SidePanel.Item("Name", R.drawable.ic_tag, null, () -> app.ask("Name of this group", called, name(called), v -> { rename(called, v); then.run(); })));
        if (hides) l.add(new SidePanel.Item("Leave it out", R.drawable.ic_eye_off, null, () -> { turn(g, false); then.run(); app.say(name(called) + " is left out. Groups, at the end, brings it back.", R.drawable.ic_eye_off, 4000); }));
        app.openPanel(name(called), "Only for you", l);
    }
}
