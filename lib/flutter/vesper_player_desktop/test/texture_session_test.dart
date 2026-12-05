import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:vesper_player_desktop/vesper_player_desktop.dart';
import 'package:vesper_player_platform_interface/vesper_player_platform_interface.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  const channel =
      MethodChannel('io.github.umbrella22.vesper_player/desktop_texture');
  final messenger =
      TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
  late List<Map<String, dynamic>> commands, messages;
  late List<String> calls;
  late VesperPlayerDesktop backend;
  setUp(() {
    commands = [];
    messages = [];
    calls = [];
    backend = VesperPlayerDesktop();
    messenger.setMockMethodCallHandler(channel, (call) async {
      calls.add(call.method);
      switch (call.method) {
        case 'create':
          return 37;
        case 'submit':
          commands.add(jsonDecode(call.arguments['wire'] as String)
              as Map<String, dynamic>);
          return null;
        case 'drain':
          if (messages.isEmpty) return null;
          final result = jsonEncode(messages);
          messages.clear();
          return result;
        case 'dispose':
        case 'keepAwake':
          return null;
      }
      throw MissingPluginException();
    });
  });
  tearDown(() => messenger.setMockMethodCallHandler(channel, null));

  void reply(Map<String, dynamic> command) {
    messages.add({
      'epoch': command['epoch'],
      'id': command['id'],
      'reply': {
        'value': {
          'playbackState': 'paused',
          'volume': 0.5,
          'muted': true,
          'timeline': {'kind': 'vod', 'durationMs': 60000, 'positionMs': 1200}
        }
      }
    });
  }

  test(
      'source replacement discards late replies and pixels, keeping the texture',
      () async {
    final first = VesperPlayerSource.local(uri: '/first.mp4');
    final second = VesperPlayerSource.localDash(
        uri: '/second.mpd', headers: {'Referer': 'https://www.example.com/'});
    final created = await backend.createPlayer(initialSource: first);
    final id = created.playerId;
    await backend.setVolume(id, .5);
    await backend.setMuted(id, true);
    final events = <VesperPlayerEvent>[];
    final subscription = backend.eventsFor(id).listen(events.add);
    final old = backend.initialize(id);
    final cancelled =
        expectLater(old, throwsA(isA<VesperPlayerCommandException>()));
    await Future<void>.delayed(Duration.zero);
    final oldCommand = commands.single;
    final next = backend.selectSource(id, second);
    await Future<void>.delayed(Duration.zero);
    await cancelled;
    final newCommand = commands.last;
    expect(newCommand['args']['volume'], .5);
    expect(newCommand['args']['muted'], true);
    expect(newCommand['args']['options']['localDash'], true);
    expect(newCommand['args']['options']['headers'], second.headers);
    reply(oldCommand);
    reply(newCommand);
    messages.add({
      'epoch': oldCommand['epoch'],
      'width': 1024,
      'height': 720,
      'elapsedMs': 1
    });
    messages.add({
      'epoch': newCommand['epoch'],
      'width': 640,
      'height': 360,
      'elapsedMs': 12
    });
    await next.timeout(const Duration(seconds: 3));
    await Future<void>.delayed(Duration.zero);
    expect(
        events
            .whereType<VesperPlayerFirstFrameEvent>()
            .single
            .observation
            .playbackEpoch,
        2);
    final snapshot =
        events.whereType<VesperPlayerSnapshotEvent>().last.snapshot;
    expect(snapshot.videoPresentation!.displayWidth, 640);
    expect(snapshot.sourceLabel, second.label);
    expect(backend.videoTextureId(id), 37);
    await subscription.cancel();
    await backend.dispose(id);
    final count = calls.length;
    await Future<void>.delayed(const Duration(milliseconds: 200));
    expect(calls.length, count);
    expect(calls.last, 'dispose');
  });

  test(
      'disposing during open completes the pending command and releases the texture',
      () async {
    final created = await backend.createPlayer(
        initialSource: VesperPlayerSource.local(uri: '/pending.mp4'));
    final pending = expectLater(backend.initialize(created.playerId),
        throwsA(isA<VesperPlayerCommandException>()));
    await Future<void>.delayed(Duration.zero);
    await backend.dispose(created.playerId);
    await pending;
    expect(backend.videoTextureId(created.playerId), isNull);
    expect(calls.where((call) => call == 'dispose'), hasLength(1));
  });
}
