import 'package:flutter/widgets.dart';

import 'data.dart';

/// Larger words for who wants them, on top of what the system says: many computers have no such setting.
class TextSize extends StatelessWidget {
  const TextSize({super.key, required this.child});
  static const all = {'1': 'Normal', '1.15': 'Large', '1.3': 'Larger'};
  final Widget child;
  @override
  Widget build(BuildContext context) {
    final by = double.tryParse(LibraryOf.of(context).choice('textsize', '1')) ?? 1, as = MediaQuery.of(context);
    return MediaQuery(data: by == 1 ? as : as.copyWith(textScaler: TextScaler.linear(as.textScaler.scale(16) / 16 * by)), child: child);
  }
}
