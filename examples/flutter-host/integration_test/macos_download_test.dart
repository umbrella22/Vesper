import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:vesper_player/vesper_player.dart';

import 'macos_media_fixture.dart';

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();
  testWidgets('pause, reopen a collection, resume from disk and play offline', (
    tester,
  ) async {
    final fixture = await macosTrackFixturePath();
    final directory = await Directory.systemTemp.createTemp(
      'vesper-macos-durable-',
    );
    addTearDown(() => directory.delete(recursive: true));
    final bytes = await File(fixture).readAsBytes();
    // More than two transfer ranges, with a valid video at the beginning.
    final body = [...bytes, ...bytes];
    final starts = <int>[];
    final server = await HttpServer.bind(InternetAddress.loopbackIPv4, 0);
    final serving = server.listen((req) async {
      final r = req.response;
      try {
        final range = req.headers.value(HttpHeaders.rangeHeader);
        final match = range == null
            ? null
            : RegExp(r'^bytes=(\d+)-(\d*)$').firstMatch(range);
        final start = match == null ? 0 : int.parse(match[1]!);
        final end = match == null || match[2]!.isEmpty
            ? body.length - 1
            : int.parse(match[2]!).clamp(start, body.length - 1);
        if (match != null) {
          r.statusCode = HttpStatus.partialContent;
          r.headers.set(
            HttpHeaders.contentRangeHeader,
            'bytes $start-$end/${body.length}',
          );
        }
        r.contentLength = end - start + 1;
        if (req.method != 'HEAD') {
          starts.add(start);
          for (int i = start; i <= end; i += 32768) {
            r.add(body.sublist(i, (i + 32768).clamp(0, end + 1)));
            await r.flush();
            await Future<void>.delayed(const Duration(milliseconds: 12));
          }
        }
        await r.close();
      } on IOException {
        /* Curl closes an in-flight range on pause. */
      }
    });
    addTearDown(() => server.close(force: true));
    addTearDown(serving.cancel);
    final config = VesperDownloadConfiguration(
      baseDirectory: directory.path,
      autoStart: false,
      runPostProcessorsOnCompletion: false,
    );
    Future<void> until(bool Function() yes) async {
      final watch = Stopwatch()..start();
      while (!yes() && watch.elapsed < const Duration(seconds: 20)) {
        await tester.pump(const Duration(milliseconds: 70));
      }
      expect(yes(), isTrue);
    }

    var manager = await VesperDownloadManager.create(configuration: config);
    addTearDown(() => manager.dispose());
    final id = (await manager.createTask(
      assetId: 'fixture',
      source: VesperDownloadSource.fromSource(
        source: VesperPlayerSource.remote(
          uri: 'http://127.0.0.1:${server.port}/tracks.mkv',
          label: 'Offline fixture',
        ),
      ),
    ))!;
    await until(() => manager.task(id)?.state == VesperDownloadState.queued);
    expect(await manager.startTask(id), isTrue);
    await until(() => starts.any((n) => n >= 1024 * 1024));
    expect(await manager.pauseTask(id), isTrue);
    await until(() => manager.task(id)?.state == VesperDownloadState.paused);
    await manager.dispose();
    manager = await VesperDownloadManager.create(configuration: config);
    expect(manager.task(id)?.state, VesperDownloadState.paused);
    starts.clear();
    expect(await manager.resumeTask(id), isTrue);
    await until(() => manager.task(id)?.state == VesperDownloadState.completed);
    expect(starts.first, greaterThanOrEqualTo(1024 * 1024));
    await server.close(force: true);
    await manager.dispose();
    manager = await VesperDownloadManager.create(configuration: config);
    final task = manager.task(id)!;
    expect(task.source.source.label, 'Offline fixture');
    expect(task.state, VesperDownloadState.completed);
    final file = File(task.assetIndex.completedPath!);
    expect(await file.readAsBytes(), orderedEquals(body));
    final player = await VesperPlayerController.create(
      initialSource: VesperPlayerSource.local(
        uri: file.uri.toString(),
        label: 'Offline fixture',
      ),
    );
    addTearDown(player.dispose);
    await player.initialize();
    await player.play();
    await until(
      () =>
          player.snapshot.timeline.positionMs > 0 &&
          player.snapshot.trackCatalog.audioTracks.length == 2,
    );
    await player.dispose();
    expect(await manager.removeTask(id), isTrue);
    await until(() => manager.task(id) == null);
    expect(await file.exists(), isFalse);
    await manager.dispose();
    manager = await VesperDownloadManager.create(configuration: config);
    expect(manager.snapshot.tasks, isEmpty);
  }, skip: !Platform.isMacOS || macosTrackFixture.isEmpty);
}
