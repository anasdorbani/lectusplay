import 'package:flutter/gestures.dart' show PointerDeviceKind;
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/engine.dart';
import 'package:lectusplay/small.dart';
import 'package:material_ui/material_ui.dart';

import 'watch_test.dart' show label, settle;

void main() {
  testWidgets('the small window of a computer: the pages keep their size, and it ends with what plays', (t) async {
    final said = <String>[];
    const line = MethodChannel('lectusplay/small');
    t.binding.defaultBinaryMessenger.setMockMethodCallHandler(line, (c) async { said.add('${c.method} ${c.arguments}'); return true; });
    Engine.make = StillEngine.new;
    SmallWindow.start(); await t.pump();
    expect(SmallWindow.can, isTrue);
    await deck.play(const Playing('x', title: 'Metropolis'));
    t.view.devicePixelRatio = 1; t.view.physicalSize = const Size(1200, 800); addTearDown(t.view.reset);
    Size? page;
    await t.pumpWidget(MaterialApp(home: ListenableBuilder(listenable: deck, builder: (_, _) => Stack(fit: StackFit.expand, children: [
      StaysLarge(child: LayoutBuilder(builder: (c, _) { page = MediaQuery.sizeOf(c); return const SizedBox.expand(); })),
      if (SmallWindow.on.value) SmallFace(deck.engine!),
    ]))));
    await SmallWindow.set(true);
    t.view.physicalSize = const Size(480, 270); await settle(t, 4);
    expect(page, const Size(1200, 800));
    final g = await t.createGesture(kind: PointerDeviceKind.mouse); await g.addPointer(location: const Offset(5, 200)); await g.moveTo(const Offset(240, 200)); await settle(t, 4);
    await t.tap(label('Pause')); await settle(t, 2);
    expect(deck.engine!.playing, isFalse);
    await t.dragFrom(const Offset(60, 200), const Offset(40, 0)); await t.pump();
    expect(said, ['can null', 'set true', 'drag null']);
    deck.close(); await settle(t, 4);
    expect((said.last, SmallWindow.on.value), ('set false', false));
    await g.removePointer(); await settle(t, 20);
  });
}
