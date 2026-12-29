import 'package:flutter_test/flutter_test.dart';

import 'look.dart';

void main() {
  for (final (n, s) in [('phone', phone), ('tablet', tablet), ('upright', upright), ('computer', computer)]) {
    testWidgets('shell on $n', (t) => look(t, 'shell-$n', s));
  }
}
