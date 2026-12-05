import 'dart:io';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';

const macosTrackFixture = String.fromEnvironment('VESPER_MACOS_TRACK_FIXTURE');

/// A sandboxed consumer can supply its own bundled fixture as an asset.
Future<String> macosTrackFixturePath([
  String fixture = macosTrackFixture,
]) async {
  if (!fixture.startsWith('asset:')) return fixture;
  final asset = fixture.substring(6);
  final data = await rootBundle.load(asset);
  final directory = await Directory.systemTemp.createTemp('vesper-tracks-');
  addTearDown(() => directory.delete(recursive: true));
  final file = File('${directory.path}/${asset.split('/').last}');
  await file.writeAsBytes(
    data.buffer.asUint8List(data.offsetInBytes, data.lengthInBytes),
  );
  return file.path;
}
