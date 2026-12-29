import 'package:flutter/services.dart';

/// This copy's version. It stands in pubspec.yaml only, which is packed with the app for this.
String version = '';

Future<void> readVersion() async => version = RegExp(r'^version:\s*([\d.]+)', multiLine: true).firstMatch(await rootBundle.loadString('pubspec.yaml'))![1]!;
