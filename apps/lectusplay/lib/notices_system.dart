import 'dart:io';
import 'dart:isolate';
import 'dart:ui' show IsolateNameServer;

import 'package:flutter/foundation.dart';
import 'package:flutter_local_notifications/flutter_local_notifications.dart';
import 'package:timezone/timezone.dart' as tz;

import 'bells.dart' show Ring;
import 'notices.dart';
import 'rust/api/home.dart' show GuestOut;

const _port = 'lectusplay.notices';

/// "No" on Android does not open the app: it is pressed in a small helper of its own, which passes it on. When the app is gone nobody hears it, and the other device goes on asking until its time is over.
@pragma('vm:entry-point')
void noticeAnswered(NotificationResponse r) => IsolateNameServer.lookupPortByName(_port)?.send([r.payload, r.actionId]);

/// The notifications of Android, iPhone, Mac, Windows and Linux.
/// "Let it in" always opens the app: a locked phone asks for its own lock first, and the app can ask for the admin's PIN.
class SystemNotices extends Notices {
  final _them = FlutterLocalNotificationsPlugin();
  bool _there = false;
  static const _in = 'in', _no = 'no', _kind = 'join', _bell = 'bell';

  static Future<void> start() async {
    final n = SystemNotices();
    try { await n._start(); } catch (e) { return debugPrint('no notifications: $e'); } // a Linux without a desktop has none
    Notices.one = n;
  }

  Future<void> _start() async {
    final icon = '${File(Platform.resolvedExecutable).parent.path}\\data\\flutter_assets\\assets\\start\\icon.png';
    const open = {DarwinNotificationActionOption.foreground};
    // It asks for nothing at the start: HomeFront does that when somebody has let a device in.
    DarwinInitializationSettings apple(Set<DarwinNotificationActionOption> no) => DarwinInitializationSettings(requestAlertPermission: false, requestBadgePermission: false, requestSoundPermission: false, notificationCategories: [
      DarwinNotificationCategory(_kind, actions: [DarwinNotificationAction.plain(_in, 'Let it in', options: open), DarwinNotificationAction.plain(_no, 'No', options: no)]),
      const DarwinNotificationCategory(_bell)]); // the page of a reminder on Apple Watch goes by this name (ios/Watch/WatchApp.swift)
    _there = await _them.initialize(
      settings: InitializationSettings(
        android: const AndroidInitializationSettings('note'),
        iOS: apple(open), // there it could only be answered by a second copy of the app
        macOS: apple(const {}),
        linux: LinuxInitializationSettings(defaultActionName: 'Open', defaultIcon: AssetsLinuxIcon('assets/start/icon.png')),
        windows: WindowsInitializationSettings(appName: 'LectusPlay', appUserModelId: 'LectusPlay.Player', guid: '7b1d3c52-0c0e-4b0f-9d53-5a1c6e2f8a47', iconPath: icon)),
      onDidReceiveNotificationResponse: (r) => _heard(r.payload, r.actionId),
      onDidReceiveBackgroundNotificationResponse: Platform.isAndroid ? noticeAnswered : null) ?? false;
    if (Platform.isAndroid) {
      final p = ReceivePort()..listen((m) { if (m case [final String? ask, final String? action]) _heard(ask, action); });
      IsolateNameServer.removePortNameMapping(_port);
      IsolateNameServer.registerPortWithName(p.sendPort, _port);
    }
    // One of them started the app.
    if (!Platform.isLinux) {
      final l = await _them.getNotificationAppLaunchDetails();
      if (l != null && l.didNotificationLaunchApp) _heard(l.notificationResponse?.payload, l.notificationResponse?.actionId);
    }
    await look();
  }

  void _heard(String? ask, String? action) { if (ask != null && ask.startsWith('bell ')) return rung(ask); if (ask != null && ask.isNotEmpty) pressed(ask, switch (action) { _in => true, _no => false, _ => null }); }

  @override
  bool get there => _there;

  AndroidFlutterLocalNotificationsPlugin? get _android => _them.resolvePlatformSpecificImplementation<AndroidFlutterLocalNotificationsPlugin>();
  @override
  Future<void> look() async {
    if (Platform.isAndroid) { allowed = await _android?.areNotificationsEnabled() ?? false; }
    else if (Platform.isIOS) { allowed = (await _them.resolvePlatformSpecificImplementation<IOSFlutterLocalNotificationsPlugin>()?.checkPermissions())?.isAlertEnabled ?? false; }
    else if (Platform.isMacOS) { allowed = (await _them.resolvePlatformSpecificImplementation<MacOSFlutterLocalNotificationsPlugin>()?.checkPermissions())?.isAlertEnabled ?? false; }
    else { allowed = _there; }
  }

  @override
  Future<bool> allow() async {
    if (allowed) return true;
    try {
      if (Platform.isAndroid) { await _android?.requestNotificationsPermission(); }
      else if (Platform.isIOS) { await _them.resolvePlatformSpecificImplementation<IOSFlutterLocalNotificationsPlugin>()?.requestPermissions(alert: true, sound: true); }
      else if (Platform.isMacOS) { await _them.resolvePlatformSpecificImplementation<MacOSFlutterLocalNotificationsPlugin>()?.requestPermissions(alert: true, sound: true); }
      await look();
    } catch (e) { debugPrint('notifications: $e'); }
    return allowed;
  }

  static int _number(String ask) => int.tryParse(ask.length > 7 ? ask.substring(0, 7) : ask, radix: 16) ?? ask.hashCode & 0xfffffff;
  Future<void> _show(int id, String title, String words, String ask, NotificationDetails how) async {
    if (!allowed) return;
    try { await _them.show(id: id, title: title, body: words.isEmpty ? null : words, payload: ask, notificationDetails: how); } catch (e) { debugPrint('notification: $e'); }
  }

  @override
  void wants(GuestOut g, String words) => _show(_number(g.ask), '${g.name} wants to join', words, g.ask, NotificationDetails(
    android: const AndroidNotificationDetails('devices', 'Your devices', channelDescription: 'A device wants to join, or has joined', importance: Importance.high, priority: Priority.high,
      // The other device asks for five minutes.
      timeoutAfter: 300000, onlyAlertOnce: true, actions: [AndroidNotificationAction(_in, 'Let it in', showsUserInterface: true), AndroidNotificationAction(_no, 'No')]),
    iOS: const DarwinNotificationDetails(categoryIdentifier: _kind), macOS: const DarwinNotificationDetails(categoryIdentifier: _kind),
    linux: const LinuxNotificationDetails(actions: [LinuxNotificationAction(key: _in, label: 'Let it in'), LinuxNotificationAction(key: _no, label: 'No')]),
    windows: const WindowsNotificationDetails(actions: [WindowsAction(content: 'Let it in', arguments: _in), WindowsAction(content: 'No', arguments: _no)])));

  @override
  void joined(String name) => _show(0, '$name is connected', '', '', const NotificationDetails(
    android: AndroidNotificationDetails('devices', 'Your devices', channelDescription: 'A device wants to join, or has joined', importance: Importance.high, priority: Priority.high, silent: true, timeoutAfter: 60000),
    iOS: DarwinNotificationDetails(presentSound: false), macOS: DarwinNotificationDetails(presentSound: false), linux: LinuxNotificationDetails(suppressSound: true, transient: true), windows: WindowsNotificationDetails()));

  @override
  void over(String ask) { if (_there) _them.cancel(id: _number(ask)).catchError((Object e) => debugPrint('notification: $e')); }

  // ---- reminders. The moment is given in UTC: it stays right when somebody travels.
  @override
  bool get rings => _there && (Platform.isAndroid || Platform.isIOS);
  @override
  bool get quiet => Platform.isIOS;
  @override
  Future<Map<int, String>> waiting() async => {for (final p in await _them.pendingNotificationRequests()) if (p.payload?.startsWith('bell ') ?? false) p.id: p.payload!};
  @override
  Future<void> hush(int id) => _them.cancel(id: id);
  @override
  Future<void> ring(Ring r) async {
    if (!allowed) return;
    // To the minute where Android lets the app; else it may come a few minutes later, which is why it comes ten before.
    final exact = Platform.isAndroid && (await _android?.canScheduleExactNotifications() ?? false);
    try {
      await _them.zonedSchedule(id: r.id, title: r.title, body: r.words, payload: r.payload, scheduledDate: tz.TZDateTime.from(r.at, tz.UTC), androidScheduleMode: exact ? AndroidScheduleMode.exactAllowWhileIdle : AndroidScheduleMode.inexactAllowWhileIdle,
        notificationDetails: const NotificationDetails(
          android: AndroidNotificationDetails('bells', 'Reminders', channelDescription: 'A match or programme you asked to be told about', importance: Importance.high, priority: Priority.high, category: AndroidNotificationCategory.reminder),
          iOS: DarwinNotificationDetails(categoryIdentifier: _bell, presentAlert: false, presentBanner: false, presentList: false, presentSound: false, interruptionLevel: InterruptionLevel.active)));
    } catch (e) { debugPrint('reminder: $e'); }
  }
}
