package dev.couch.browser;

import org.json.JSONException;
import org.json.JSONObject;

import java.nio.charset.StandardCharsets;
import java.security.GeneralSecurityException;
import java.security.MessageDigest;
import java.text.Normalizer;

import javax.crypto.Mac;
import javax.crypto.spec.SecretKeySpec;

/**
 * A name and a password for LectusPlay Home (docs/home.md, "Signing in"). The password stays on this TV: Home only gets a proof that is good once,
 * and keeps something nobody can sign in with. Nothing here is ever logged. The slow part takes a moment: off the screen's thread.
 */
final class Login {
    private Login() { }

    static final int ROUNDS = 100000, SHORTEST = 6;

    static String hex(byte[] b) { StringBuilder s = new StringBuilder(); for (byte x : b) s.append(Character.forDigit(x >> 4 & 15, 16)).append(Character.forDigit(x & 15, 16)); return s.toString(); }
    static byte[] bytes(String hex) { byte[] b = new byte[hex.length() / 2]; for (int i = 0; i < b.length; i++) b[i] = (byte) Integer.parseInt(hex.substring(2 * i, 2 * i + 2), 16); return b; }

    private static byte[] hmac(byte[] key, String text) throws GeneralSecurityException {
        Mac m = Mac.getInstance("HmacSHA256");
        m.init(new SecretKeySpec(key, "HmacSHA256"));
        return m.doFinal(text.getBytes(StandardCharsets.UTF_8));
    }

    /** PBKDF2-HMAC-SHA256, one block. By hand, since old Fire TVs do not have it. */
    static byte[] slow(String secret, byte[] salt, int rounds) throws GeneralSecurityException {
        Mac m = Mac.getInstance("HmacSHA256");
        m.init(new SecretKeySpec(secret.getBytes(StandardCharsets.UTF_8), "HmacSHA256"));
        m.update(salt);
        byte[] u = m.doFinal(new byte[]{0, 0, 0, 1}), all = u.clone();
        for (int n = 1; n < rounds; n++) { u = m.doFinal(u); for (int i = 0; i < all.length; i++) all[i] ^= u[i]; }
        return all;
    }

    static byte[] key(String password, String salt, int rounds) throws GeneralSecurityException { return hmac(slow(Normalizer.normalize(password, Normalizer.Form.NFC), bytes(salt), rounds), "Client Key"); }
    static byte[] stored(byte[] key) throws GeneralSecurityException { return MessageDigest.getInstance("SHA-256").digest(key); }

    static String proof(byte[] key, String nonce, String device) throws GeneralSecurityException {
        byte[] with = hmac(stored(key), nonce + device), out = new byte[key.length];
        for (int i = 0; i < out.length; i++) out[i] = (byte) (key[i] ^ with[i]);
        return hex(out);
    }

    /** What Home keeps for somebody. */
    static JSONObject make(String name, String password) throws GeneralSecurityException, JSONException {
        byte[] salt = new byte[16];
        new java.security.SecureRandom().nextBytes(salt);
        return new JSONObject().put("name", name.trim()).put("salt", hex(salt)).put("rounds", ROUNDS).put("stored", hex(stored(key(password, hex(salt), ROUNDS))));
    }
}
