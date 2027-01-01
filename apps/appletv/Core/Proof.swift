import CommonCrypto
import CryptoKit
import Foundation

/// Passwords, PINs and the proof that a Home is the right one. What is sent never gives away a password or a token (docs/home.md).
enum Proof {
    static func slow(_ secret: String, salt: Data, rounds: Int) -> Data {
        let word = Array(secret.utf8), salt = Array(salt)
        var out = [UInt8](repeating: 0, count: 32)
        let code = word.withUnsafeBytes { w in
            CCKeyDerivationPBKDF(CCPBKDFAlgorithm(kCCPBKDF2), w.baseAddress?.assumingMemoryBound(to: CChar.self), word.count, salt, salt.count, CCPseudoRandomAlgorithm(kCCPRFHmacAlgSHA256), UInt32(rounds), &out, out.count)
        }
        return code == kCCSuccess ? Data(out) : Data()
    }
    static func mac(_ key: Data, _ text: String) -> Data { Data(HMAC<SHA256>.authenticationCode(for: Data(text.utf8), using: SymmetricKey(data: key))) }

    /// Signing in: `key XOR HMAC(stored, nonce + device)`, in hex.
    static func login(password: String, salt: String, rounds: Int, nonce: String, device: String) -> String {
        let key = mac(slow(password.precomposedStringWithCanonicalMapping, salt: Data(hex: salt), rounds: rounds), "Client Key")
        let signed = mac(Data(SHA256.hash(data: key)), nonce + device)
        return Data(zip(key, signed).map { $0 ^ $1 }).hex
    }
    static func pin(_ typed: String, salt: String, hash: String) -> Bool { slow(typed, salt: Data(hex: salt), rounds: 100_000).hex == hash }

    /// What this device shows, and what only the right Home can answer.
    static func home(token: String, nonce: String, at: String, id: String) -> (who: String, proof: String) {
        let key = mac(Data(SHA256.hash(data: Data(token.utf8))), "lectusplay proof")
        return (mac(key, "device\n\(nonce)\n\(at)").hex, mac(key, "home\n\(nonce)\n\(at)\n\(id)").hex)
    }
    static func random(_ bytes: Int) -> String { Data((0..<bytes).map { _ in UInt8.random(in: 0...255) }).hex }
}
extension Data {
    var hex: String { map { String(format: "%02x", $0) }.joined() }
    init(hex: String) {
        let l = Array(hex.utf8)
        self.init(stride(from: 0, to: l.count - 1, by: 2).compactMap { UInt8(String(decoding: l[$0...$0 + 1], as: UTF8.self), radix: 16) })
    }
}
