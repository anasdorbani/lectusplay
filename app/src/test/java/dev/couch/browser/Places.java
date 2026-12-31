package dev.couch.browser;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.net.InetAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

/** Stands in for every place on the web, each at a port of its own on this computer. Answers by the first rule whose word is in the question, else 404, and keeps what was asked. */
final class Places implements AutoCloseable {
    private static final String[] ALL = {"tmdb", "tmdbimg", "trakt", "omdb", "wiki", "wikidata", "tvmaze", "commons"};
    private final List<ServerSocket> doors = new ArrayList<>();
    private volatile List<String[]> rules;
    final List<String> asked = Collections.synchronizedList(new ArrayList<>());

    Places(Tv tv, List<String[]> rules) throws IOException {
        this.rules = rules;
        for (String place : ALL) {
            ServerSocket s = new ServerSocket(0, 50, InetAddress.getByName("127.0.0.1"));
            doors.add(s);
            tv.keep("test." + place, "http://127.0.0.1:" + s.getLocalPort() + "/" + place);
            Thread t = new Thread(() -> { while (!s.isClosed()) try { Socket c = s.accept(); new Thread(() -> one(c)).start(); } catch (IOException e) { return; } });
            t.setDaemon(true);
            t.start();
        }
    }

    /** The answers of a file in src/test/resources, after those given here: {word, answer}, "!429 1" for an error with Retry-After. */
    static List<String[]> file(String name, String[]... first) throws Exception {
        List<String[]> l = new ArrayList<>(java.util.Arrays.asList(first));
        String all;
        try (InputStream in = Places.class.getResourceAsStream("/" + name)) { all = new String(in.readAllBytes(), StandardCharsets.UTF_8); }
        String[] parts = all.split("\n(?=@)");
        for (int i = 1; i < parts.length; i++) {
            int end = parts[i].indexOf('\n');
            String head = parts[i].substring(0, end), body = parts[i].substring(end + 1).trim();
            if (!head.startsWith("@rows ")) { l.add(new String[]{head.substring(2), body}); continue; }
            JSONArray rows = new JSONArray();
            for (String r : body.split("\n")) {
                JSONObject o = new JSONObject();
                for (String f : r.split("\\|")) o.put(f.split("=", 2)[0], new JSONObject().put("value", f.split("=", 2)[1].replace("Q:", "http://www.wikidata.org/entity/")));
                rows.put(o);
            }
            l.add(new String[]{head.substring(6), new JSONObject().put("results", new JSONObject().put("bindings", rows)).toString()});
        }
        return l;
    }

    void rules(List<String[]> l) { rules = l; }
    int count(String word) { int n = 0; synchronized (asked) { for (String q : asked) if (q.contains(word)) n++; } return n; }

    private void one(Socket c) {
        try (Socket k = c) {
            BufferedReader r = new BufferedReader(new InputStreamReader(c.getInputStream(), StandardCharsets.UTF_8));
            StringBuilder q = new StringBuilder();
            for (String l; (l = r.readLine()) != null && !l.isEmpty(); ) q.append(l).append('\n');
            String said = "!404";
            for (String[] rule : rules) if (q.indexOf(rule[0]) >= 0) { said = rule[1]; break; }
            asked.add(q.toString());
            boolean bad = said.startsWith("!");
            byte[] b = bad ? new byte[0] : said.getBytes(StandardCharsets.UTF_8);
            String head = "HTTP/1.1 " + (bad ? said.substring(1, 4) : "200") + " X\r\nConnection: close\r\n" + (bad && said.length() > 5 ? "Retry-After: " + said.substring(5) + "\r\n" : "") + "Content-Length: " + b.length + "\r\n\r\n";
            k.getOutputStream().write(head.getBytes(StandardCharsets.US_ASCII));
            k.getOutputStream().write(b);
            k.getOutputStream().flush();
        } catch (IOException ignored) { }
    }

    @Override public void close() throws IOException { for (ServerSocket s : doors) s.close(); }
}
