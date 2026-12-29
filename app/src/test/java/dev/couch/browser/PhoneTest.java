package dev.couch.browser;

import static org.junit.Assert.*;

import android.graphics.Bitmap;

import org.json.JSONObject;
import org.junit.After;
import org.junit.Before;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.annotation.Config;
import org.robolectric.annotation.GraphicsMode;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.util.HashMap;
import java.util.Map;

/** The QR code and the page for the phone. */
@RunWith(RobolectricTestRunner.class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = 30)
public class PhoneTest {
    /** Reads a code back by the standard: format bits, mask, zigzag, blocks, check bytes, text. */
    static String read(boolean[][] d) {
        int n = d.length, v = (n - 17) / 4, one = 0, two = 0;
        for (int i = 14; i >= 0; i--) {
            one = one * 2 + (d[i < 6 ? i : i < 8 ? i + 1 : 8][i < 8 ? 8 : i == 8 ? 7 : 14 - i] ? 1 : 0);
            two = two * 2 + (d[i < 8 ? 8 : n - 15 + i][i < 8 ? n - 1 - i : 8] ? 1 : 0);
        }
        assertEquals("both copies of the format", one, two);
        assertTrue("the dark module", d[n - 8][8]);
        int[] known = {0x5412, 0x5125, 0x5E7C, 0x5B4B, 0x45F9, 0x40CE, 0x4F97, 0x4AA0};      // level M, from the standard's table
        int mask = 0;
        while (known[mask] != one) mask++;
        StringBuilder bits = new StringBuilder();
        boolean up = true;
        for (int right = n - 1; right > 0; right -= 2, up = !up) {
            if (right == 6) right--;
            for (int k = 0; k < n; k++) for (int c = right; c > right - 2; c--) {
                int r = up ? n - 1 - k : k;
                boolean corner = r < 9 && c < 9 || r < 9 && c >= n - 8 || r >= n - 8 && c < 9, small = v > 1 && Math.abs(r - n + 7) < 3 && Math.abs(c - n + 7) < 3;
                if (!corner && !small && r != 6 && c != 6) bits.append(d[r][c] ^ Qr.flips(mask, r, c) ? '1' : '0');
            }
        }
        int[][] shape = {{}, {1, 16, 10}, {1, 28, 16}, {1, 44, 26}, {2, 32, 18}, {2, 43, 24}, {4, 27, 16}};
        int blocks = shape[v][0], data = shape[v][1], check = shape[v][2];
        StringBuilder text = new StringBuilder();
        for (int b = 0; b < blocks; b++) {
            int[] w = new int[data + check];
            for (int i = 0; i < w.length; i++) w[i] = Integer.parseInt(bits.substring((i * blocks + b) * 8, (i * blocks + b) * 8 + 8), 2);
            for (int e = 0, x = 1; e < check; e++, x = times(x, 2)) {
                int sum = 0;
                for (int c : w) sum = times(sum, x) ^ c;
                assertEquals("check bytes", 0, sum);
            }
            for (int i = 0; i < data; i++) text.append(String.format("%8s", Integer.toBinaryString(w[i])).replace(' ', '0'));
        }
        assertEquals("0100", text.substring(0, 4));
        byte[] out = new byte[Integer.parseInt(text.substring(4, 12), 2)];
        for (int i = 0; i < out.length; i++) out[i] = (byte) Integer.parseInt(text.substring(12 + i * 8, 20 + i * 8), 2);
        return new String(out, StandardCharsets.UTF_8);
    }

    private static int times(int a, int b) { int r = 0; for (int i = 7; i >= 0; i--) { r = r << 1 ^ (r >> 7) * 0x11D; if ((b >> i & 1) == 1) r ^= a; } return r; }

    /** Every length there is, and pictures of some in app/build/qr for other readers. */
    @Test public void codesReadBack() throws Exception {
        File dir = new File("build/qr");
        dir.mkdirs();
        StringBuilder list = new StringBuilder();
        String[] real = {"http://192.168.1.150:8090/#0412", "http://10.0.0.7:8090/#9999", "http://172.16.254.254:8090/#0000", "http://a.b/", "x", "caf\u00e9 \u2603"};
        for (int i = 0; i <= 106 + real.length; i++) {
            StringBuilder s = new StringBuilder(i < 107 ? "http://192.168.1.20:8090/".substring(0, Math.min(25, i)) : real[i - 107]);
            while (i < 107 && s.length() < i) s.append((char) ('!' + (s.length() * 31 + i * 7) % 90));
            boolean[][] d = Qr.make(s.toString());
            assertEquals(s.toString(), read(d));
            if (i == 0) continue;
            int n = d.length;
            Bitmap b = Bitmap.createBitmap((n + 8) * 8, (n + 8) * 8, Bitmap.Config.ARGB_8888);
            b.eraseColor(0xFFFFFFFF);
            for (int y = 0; y < n * 8; y++) for (int x = 0; x < n * 8; x++) if (d[y / 8][x / 8]) b.setPixel(x + 32, y + 32, 0xFF000000);
            try (FileOutputStream o = new FileOutputStream(new File(dir, i + ".png"))) { b.compress(Bitmap.CompressFormat.PNG, 100, o); }
            list.append(i).append('\t').append(s).append('\n');
        }
        java.nio.file.Files.write(new File(dir, "list.txt").toPath(), list.toString().getBytes(StandardCharsets.UTF_8));
        try { Qr.make(new String(new char[107]).replace('\0', 'a')); fail("too long"); } catch (IllegalArgumentException expected) { }
    }

    private PhonePage page;
    private final Map<String, String> got = new HashMap<>();

    @Before public void start() throws Exception {
        page = new PhonePage(new PhonePage.Host() {
            @Override public String send(PhonePage.Want w, Map<String, String> f) { got.putAll(f); return "ok"; }
            @Override public String backup() { return "{}"; }
            @Override public byte[] file(String path) { return path.equals("/") ? "<title>LectusPlay</title>".getBytes() : null; }
            @Override public Object ask(String path, Map<String, String> f) { got.putAll(f); return path.equals("/pic") ? new byte[]{1, 2, 3} : path.equals("/do") ? "done" : null; }
            @Override public void joined(String name) { got.put("joined", name); }
        }, new PhonePage.Phones(phones()));
        page.want = new PhonePage.Want("text", "Search \"it\"", "Words", "Go", false, (s, send) -> { });
        page.open();
    }
    @After public void stop() { page.close(); }
    private static android.content.SharedPreferences phones() { return org.robolectric.RuntimeEnvironment.getApplication().getSharedPreferences("phones", 0); }

    /** An icon and a button with the same name once left the Play button dead. */
    @Test public void nothingOnThePageSharesItsName() throws Exception {
        String s = new String(java.nio.file.Files.readAllBytes(new java.io.File("src/main/assets/remote.html").toPath()), "UTF-8");
        java.util.Set<String> seen = new java.util.HashSet<>();
        java.util.regex.Matcher m = java.util.regex.Pattern.compile("[ <]id=\"?([\\w-]+)").matcher(s);
        while (m.find()) assertTrue(m.group(1) + " is there twice", seen.add(m.group(1)));
        assertTrue(seen.size() > 40);
    }

    @Test public void aPhoneStaysKnownUntilItIsForgotten() throws Exception {
        String r = unlock(page.code), pass = new JSONObject(r.substring(r.indexOf("\r\n\r\n") + 4)).getString("pass"), at = "192.168.1.9:8090";
        assertEquals("Computer", got.get("joined"));
        assertFalse("only a print is kept", phones().getAll().toString().contains(pass));
        page.want = null;                                          // the code is no longer on the screen
        assertTrue(ask(at, "/do", pass, "{\"what\":\"key\",\"key\":\"up\"}").endsWith("done"));
        assertTrue(ask(at, "/pic", pass, "{\"id\":\"x\"}").startsWith("HTTP/1.1 200"));
        assertTrue(ask(at, "/other", pass, "{}").startsWith("HTTP/1.1 404"));
        assertTrue(ask(at, "/nothing.txt", "", null).startsWith("HTTP/1.1 404"));
        assertTrue("no code can be tried now", unlock(page.code).startsWith("HTTP/1.1 403"));
        assertTrue("passwords only with the code open", ask(at, "/backup", pass, "{}").startsWith("HTTP/1.1 409"));
        assertTrue(ask(at, "/do", pass, "{\"what\":\"restore\",\"data\":\"{}\"}").startsWith("HTTP/1.1 409"));
        page.fresh();
        assertTrue("a new code does not send it away", ask(at, "/do", pass, "{}").startsWith("HTTP/1.1 200"));
        page.phones.forget();
        assertTrue(ask(at, "/do", pass, "{}").startsWith("HTTP/1.1 403"));
        assertEquals("iPhone", PhonePage.kind("Mozilla/5.0 (iPhone; CPU iPhone OS 19_0)"));
    }

    private static String ask(String host, String path, String pass, String body) throws Exception {
        try (Socket s = new Socket("127.0.0.1", PhonePage.PORT)) {
            byte[] b = body == null ? new byte[0] : body.getBytes(StandardCharsets.UTF_8);
            s.getOutputStream().write(((body == null ? "GET " : "POST ") + path + " HTTP/1.1\r\nHost: " + host + "\r\nX-Pass: " + pass + "\r\nContent-Length: " + b.length + "\r\n\r\n").getBytes(StandardCharsets.UTF_8));
            s.getOutputStream().write(b);
            ByteArrayOutputStream o = new ByteArrayOutputStream();
            for (int c; (c = s.getInputStream().read()) >= 0; ) o.write(c);
            return new String(o.toByteArray(), StandardCharsets.UTF_8);
        }
    }
    private static String unlock(String code) throws Exception { return ask("192.168.1.9:8090", "/unlock", "", "{\"code\":\"" + code + "\"}"); }
    private String wrong() { return page.code.equals("1111") ? "2222" : "1111"; }

    @Test public void needsTheCode() throws Exception {
        assertEquals("a made-up name gets nothing", "", ask("evil.example", "/", "", null));
        assertTrue(ask("192.168.1.9:8090", "/", "", null).contains("<title>LectusPlay</title>"));
        assertTrue(ask("192.168.1.9:8090", "/send", "", "{\"what\":\"text\"}").startsWith("HTTP/1.1 403"));
        assertTrue(got.isEmpty());
        String r = unlock(page.code);
        JSONObject o = new JSONObject(r.substring(r.indexOf("\r\n\r\n") + 4));
        assertEquals("Search \"it\"", o.getString("title"));
        assertTrue(ask("192.168.1.9:8090", "/send", o.getString("pass"), "{\"what\":\"text\",\"text\":\"abc\"}").endsWith("ok"));
        assertEquals("abc", got.get("text"));
        page.close();
        assertFalse(page.running());
        try { assertEquals("still answering", "", unlock(page.code)); } catch (java.net.SocketException expected) { }
        page.open();
        assertTrue("the same code after a pause", unlock(page.code).startsWith("HTTP/1.1 200"));
    }

    @Test public void fiveWrongCodesMakeANewOne() throws Exception {
        String old = page.code, bad = wrong();
        for (int i = 0; i < 5; i++) assertTrue(unlock(bad).startsWith("HTTP/1.1 403"));
        assertTrue(unlock(old).startsWith("HTTP/1.1 429"));
        assertTrue("locked for everybody", unlock(page.code).startsWith("HTTP/1.1 429"));
    }

    @Test public void onlyPlainText() {
        assertEquals("a b c", PhonePage.plain("a\n\u0000b\tc", 200));
        assertEquals("ab", PhonePage.plain("a\u202Eb\u2066", 200));
        assertEquals(200, PhonePage.plain(new String(new char[5000]).replace('\0', 'x'), 200).length());
        assertEquals("no half letters", "ab", PhonePage.plain("ab\uD83D\uDE00", 3));
        assertEquals("", PhonePage.plain(null, 5));
    }
}
