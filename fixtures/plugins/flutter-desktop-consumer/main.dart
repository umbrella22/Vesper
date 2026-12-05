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
    runApp(
      Directionality(
        textDirection: TextDirection.ltr,
        child: VesperPlayerView(controller: player),
      ),
    );
    await player.setMuted(true);
    await player.setVolume(0.37);
    await player.initialize();
    await player.play();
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
    await controller?.dispose();
    await directory.delete(recursive: true);
  }
}
