import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/suit.dart';

/// Which size of the picture suits the line: the cases of the TV app (FitTest.java). The clock counts in half seconds, as in the player.
void main() {
  const movie = 40000000;
  var t = 1000;
  int go(Suit f, double seconds, {required bool waits, bool begins = false, int speed = 0, int line = 0, int ahead = 0}) {
    var r = f.now;
    for (var i = 0; i < seconds * 2; i++, t += 500) { r = f.look(t, waits: waits, begins: begins, speed: speed, line: line, ahead: ahead, high: 2160, bits: movie); }
    return r;
  }
  int plays(Suit f, double seconds, int line) => go(f, seconds, waits: false, line: line, ahead: 60000);
  int stands(Suit f, double seconds, int speed) => go(f, seconds, waits: true, speed: speed);

  test('goes down when the picture stops', () {
    var f = Suit();
    expect(plays(f, 60, 0), 0);
    expect(stands(f, 2, 11000000), 0, reason: 'a short stop is no reason');
    expect(plays(f, 120, 0), 0);
    expect(stands(f, 3.5, 11000000), 1080, reason: 'what fits at once, not step by step');
    plays(f, 120, 0);
    expect(stands(f, 3.5, 2000000), 480);
    expect(stands(f, 60, 500000), 480, reason: 'nothing is smaller');
    f = Suit();
    expect(stands(f, 3.5, 100000), 480, reason: 'the smallest, however slow');
    f = Suit();
    expect(stands(f, 60, 0), 0, reason: 'nothing comes at all: that is not the size');
    f = Suit();
    plays(f, 20, 0); stands(f, 1, 6000000); plays(f, 20, 0);
    expect(stands(f, 1.5, 6000000), 720, reason: 'the second stop in a minute');
    f = Suit();
    expect(go(f, 9, waits: true, begins: true, speed: 6000000), 0, reason: 'the beginning may take longer');
    expect(go(f, 2, waits: true, begins: true, speed: 6000000), 720);
  });

  test('goes up carefully', () {
    final f = Suit();
    plays(f, 10, 0);
    expect(stands(f, 3.5, 3000000), 480);
    expect(plays(f, 170, 200000000), 480, reason: 'not so soon');
    expect(go(f, 60, waits: false, line: 200000000, ahead: 5000), 480, reason: 'nor with little in hand');
    expect(plays(f, 60, 5000000), 480, reason: 'nor when it would only just fit');
    expect(plays(f, 1, 9000000), 720);
    expect(plays(f, 200, 70000000), 0);
    // Too early: it comes down again, and waits twice as long before it tries once more.
    expect(stands(f, 3.5, 12000000), 1080);
    expect(plays(f, 350, 70000000), 1080);
    expect(plays(f, 20, 70000000), 0);
    f.pick(720, auto: true); f.broken = true;
    expect(plays(f, 1000, 200000000), 1080, reason: 'the film itself does not open here');
  });

  test('the choice of the viewer stays', () {
    final f = Suit()..pick(720, auto: false);
    expect(stands(f, 60, 100000), 720);
    expect(plays(f, 4000, 200000000), 720);
    f.pick(0, auto: false);
    expect(stands(f, 60, 100000), 0);
    f.pick(0, auto: true); f.stuck = true;
    expect(stands(f, 60, 100000), 0, reason: 'the server made nothing smaller of it');
  });

  test('only sizes that help', () {
    expect([Suit.helps(1080, 2160, movie), Suit.helps(480, 2160, 0), Suit.helps(1080, 1080, 30000000), Suit.helps(480, 1080, 3000000), Suit.helps(1080, 0, 0)], everyElement(true));
    expect([Suit.helps(1080, 1080, 9000000), Suit.helps(1080, 1080, 0), Suit.helps(1080, 720, 30000000), Suit.helps(720, 1080, 3000000)], everyElement(false));
  });

  test('words', () {
    expect([for (final b in [40000000, 8000000, 1500000, 9960000]) Suit.speed(b)], ['40 Mbit/s', '8 Mbit/s', '1.5 Mbit/s', '10 Mbit/s']);
    final f = Suit();
    expect(f.why('This device can’t play its picture as it is.', 'Home', 'movie'), 'This device can’t play its picture as it is. Home converts it.');
    expect(f.why('', 'your server', 'episode'), 'This device does not play the episode as it is. Your server converts it.');
    f.now = 720;
    expect(f.why('Its picture is too large for this device.', 'Home', 'movie'), 'The connection is slow just now, so Home makes the movie smaller.');
    f.auto = false;
    expect(f.why('', 'your server', 'movie'), 'Your server makes the movie smaller, as you chose.');
  });
}
