import 'dart:async';
import 'dart:io';

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:vesper_player/vesper_player.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  try {
    await verifyReleasePlayback().timeout(const Duration(seconds: 45));
  } catch (error, stack) {
    stderr.writeln('$error\n$stack');
    exit(1);
  }
  exit(0);
}

Future<void> verifyReleasePlayback() async {
  final directory = await Directory.systemTemp.createTemp('vesper-release-');
  VesperPlayerController? controller;
  Timer? monitor;
  try {
    const fixture = String.fromEnvironment(
      'VESPER_RELEASE_FIXTURE',
      defaultValue: 'tracks.mkv',
    );
    final data = await rootBundle.load('assets/$fixture');
    final file = File('${directory.path}/$fixture');
    await file.writeAsBytes(
      data.buffer.asUint8List(data.offsetInBytes, data.lengthInBytes),
    );
    final player = controller = await VesperPlayerController.create(
      initialSource: VesperPlayerSource.local(uri: file.uri.toString()),
    );
    stdout.writeln('Created playback controller.');
    monitor = Timer.periodic(const Duration(seconds: 4), (_) {
      final snap = player.snapshot;
      stdout.writeln(
        'state=${snap.playbackState} pos=${snap.timeline.positionMs} '
        'surface=${snap.hasVideoSurface} picture=${snap.videoPresentation?.displayWidth} '
        'frame=${snap.playbackDiagnostics?.firstFrame?.kind} '
        'volume=${snap.volume} muted=${snap.muted} error=${snap.lastError?.message}',
      );
    });
    runApp(
      Directionality(
        textDirection: TextDirection.ltr,
        child: VesperPlayerView(controller: player),
      ),
    );
    stdout.writeln("Starting player.setMuted(true)");
    await player.setMuted(true);
    stdout.writeln("Completed player.setMuted(true)");
    stdout.writeln("Starting player.setVolume(0.37)");
    await player.setVolume(0.37);
    stdout.writeln("Completed player.setVolume(0.37)");
    stdout.writeln("Starting player.initialize()");
    await player.initialize();
    stdout.writeln("Completed player.initialize()");
    stdout.writeln("Starting player.play()");
    await player.play();
    stdout.writeln("Completed player.play()");
    final expectedFrame = Platform.isMacOS
        ? VesperFirstFrameObservationKind.metalDrawablePresented
        : VesperFirstFrameObservationKind.flutterTextureAcquired;
    final frame = await player.snapshots.firstWhere(
      (snapshot) =>
          snapshot.hasVideoSurface &&
          snapshot.playbackDiagnostics?.firstFrame?.kind == expectedFrame &&
          snapshot.videoPresentation != null &&
          snapshot.timeline.positionMs > 0 &&
          snapshot.muted &&
          snapshot.volume == 0.37,
    );
    await player.pause();
    await player.setMuted(false);
    final restored = player.snapshot;
    if (restored.muted || restored.volume != 0.37) {
      await player.snapshots.firstWhere((s) => !s.muted && s.volume == 0.37);
    }
    final picture = frame.videoPresentation!;
    stdout.writeln(
      'Release playback: ${picture.displayWidth.toInt()}x'
      '${picture.displayHeight.toInt()}, ${frame.timeline.positionMs} ms, '
      '${expectedFrame.name}, session volume 0.37 retained after unmute.',
    );
  } finally {
    monitor?.cancel();
    await controller?.dispose();
    await directory.delete(recursive: true);
  }
}
