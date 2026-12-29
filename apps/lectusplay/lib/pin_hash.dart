import 'dart:convert';
import 'dart:math';
import 'dart:typed_data';

import 'package:crypto/crypto.dart';

/// A PIN as docs/home.md has it: {salt, hash} in hex, PBKDF2-HMAC-SHA256 with 100,000 rounds. The rounds are done here on bare numbers, as package:crypto would take seconds on a phone.
Map<String, String> hashPin(String digits, {String? salt, int rounds = 100000}) {
  final r = Random.secure(), s = salt ?? _hex([for (var i = 0; i < 16; i++) r.nextInt(256)]);
  return {'salt': s, 'hash': _pbkdf2(utf8.encode(digits), [for (var i = 0; i + 1 < s.length; i += 2) int.parse(s.substring(i, i + 2), radix: 16)], rounds)};
}

/// Also one from before, base64 of SHA-256 of the salt and the digits, which stands under "old" until it was typed once.
bool pinRight(Map<String, dynamic> pin, String digits) {
  final salt = pin['salt'] as String? ?? '';
  if (pin['old'] case final String old) return base64Encode(sha256.convert(utf8.encode(salt + digits)).bytes) == old;
  try { return hashPin(digits, salt: salt)['hash'] == pin['hash']; } on FormatException { return false; }
}

String _hex(List<int> l) => [for (final b in l) b.toRadixString(16).padLeft(2, '0')].join();

String _pbkdf2(List<int> password, List<int> salt, int rounds) {
  final key = Uint8List(64)..setAll(0, password.length > 64 ? sha256.convert(password).bytes : password);
  Uint32List pad(int by) { final w = Uint32List(16); for (var i = 0; i < 64; i++) { w[i >> 2] |= (key[i] ^ by) << (24 - (i & 3) * 8); } return _mix(_start, w); }
  final inner = pad(0x36), outer = pad(0x5c);
  // The first round takes the salt, the others the 32 bytes before.
  final first = Hmac(sha256, password).convert([...salt, 0, 0, 0, 1]).bytes, u = Uint32List(16);
  for (var i = 0; i < 32; i++) { u[i >> 2] |= first[i] << (24 - (i & 3) * 8); }
  u[8] = 0x80000000; u[15] = (64 + 32) * 8;
  final out = Uint32List(8)..setRange(0, 8, u);
  for (var n = 1; n < rounds; n++) {
    u.setRange(0, 8, _mix(inner, u));
    u.setRange(0, 8, _mix(outer, u));
    for (var i = 0; i < 8; i++) { out[i] ^= u[i]; }
  }
  return [for (final w in out) w.toRadixString(16).padLeft(8, '0')].join();
}

/// One block of SHA-256.
Uint32List _mix(Uint32List from, Uint32List block) {
  final w = _w..setRange(0, 16, block);
  for (var i = 16; i < 64; i++) {
    final x = w[i - 15], y = w[i - 2];
    w[i] = w[i - 16] + ((x >> 7 | x << 25) ^ (x >> 18 | x << 14) ^ x >> 3).toUnsigned(32) + w[i - 7] + ((y >> 17 | y << 15) ^ (y >> 19 | y << 13) ^ y >> 10).toUnsigned(32);
  }
  var a = from[0], b = from[1], c = from[2], d = from[3], e = from[4], f = from[5], g = from[6], h = from[7];
  for (var i = 0; i < 64; i++) {
    final s = ((e >> 6 | e << 26) ^ (e >> 11 | e << 21) ^ (e >> 25 | e << 7)) & 0xFFFFFFFF, p = h + s + (e & f ^ ~e & 0xFFFFFFFF & g) + _k[i] + w[i];
    final t = ((a >> 2 | a << 30) ^ (a >> 13 | a << 19) ^ (a >> 22 | a << 10)) & 0xFFFFFFFF, q = t + (a & b ^ a & c ^ b & c);
    h = g; g = f; f = e; e = (d + p) & 0xFFFFFFFF; d = c; c = b; b = a; a = (p + q) & 0xFFFFFFFF;
  }
  return Uint32List(8)..[0] = from[0] + a..[1] = from[1] + b..[2] = from[2] + c..[3] = from[3] + d..[4] = from[4] + e..[5] = from[5] + f..[6] = from[6] + g..[7] = from[7] + h;
}

final _w = Uint32List(64);
final _start = Uint32List.fromList(const [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19]);
final _k = Uint32List.fromList(const [
  0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
  0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
  0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
  0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
  0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
  0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
  0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
  0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
]);
