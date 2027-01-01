import 'data.dart';
import 'home_sync.dart';

/// A library that gives titles by their keys without asking anybody for more about them. Those that are not there are left out.
abstract interface class ByKey {
  Future<List<Item>> byKeys(List<String> keys);
}

/// A row that a plug-in of LectusPlay Home thought of (docs/plugins.md). Home names only titles of its own library.
class PlugRow {
  const PlugRow(this.id, this.name, this.from, this.items);
  final String id, name, from;
  final List<Item> items;
}

/// So many titles of a row are shown.
const _most = 20;

/// The rows for whoever watches here. None when there is no Home, when it is an older one, and when it does not answer.
Future<List<PlugRow>> plugRows(Library lib) async {
  final own = lib.services.where((s) => s.kind == 'home' && s.on).firstOrNull;
  if (own == null || lib is! HomeHost || lib is! ByKey || !(lib as HomeHost).home.joined) return const [];
  try {
    final said = await (lib as HomeHost).home.request('GET', '/v1/rows?who=${Uri.encodeQueryComponent(lib.me.id)}'), out = <PlugRow>[];
    for (final r in said is Map && said['rows'] is List ? said['rows'] as List : const []) {
      if (r is! Map || r['items'] is! List) continue;
      final items = await (lib as ByKey).byKeys([for (final i in (r['items'] as List).take(_most)) if (i is Map) '${own.id}:${i['kind']}:${i['id']}']);
      if (items.isNotEmpty) out.add(PlugRow('${r['id']}', '${r['name']}', '${r['from']}', items));
    }
    return out;
  } catch (_) { return const []; }
}
