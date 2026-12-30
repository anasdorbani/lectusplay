import 'rust/api/home.dart' show GuestOut;

/// What the system itself shows while the app is behind something else (lib/screens/devices.dart, HomeFront). This one shows nothing: browsers on http cannot, and tests need not.
/// [SystemNotices] is the real one. Nobody outside the house sends anything, so an app that is closed hears nothing.
class Notices {
  static Notices one = Notices();

  /// The system lets the app show them.
  bool allowed = false;

  /// This device could show them, if somebody lets it.
  bool get there => false;

  /// Somebody pressed one: which question, and true for "Let it in", false for "No", null for the notification itself.
  void Function(String ask, bool? ok)? _to;
  (String, bool?)? _waits;
  void listen(void Function(String ask, bool? ok)? to) {
    _to = to;
    if (to != null) { if (_waits case final w?) { _waits = null; to(w.$1, w.$2); } }
  }
  void pressed(String ask, bool? ok) => _to == null ? _waits = (ask, ok) : _to!(ask, ok);

  /// Looks again: it may have been changed in the settings of the system.
  Future<void> look() async {}

  /// Lets the system ask, where it asks. Whether they are allowed then.
  Future<bool> allow() async => allowed;
  void wants(GuestOut g, String words) {}
  void joined(String name) {}

  /// The question was answered, or its time is over.
  void over(String ask) {}
}
