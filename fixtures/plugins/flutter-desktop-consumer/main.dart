import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:vesper_player/vesper_player.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  try {
    await verifyReleasePlayback().timeout(const Duration(seconds: 45));
  } catch (error, stack) {
    final receipt = Platform.environment['VESPER_CONSUMER_RECEIPT'];
    if (receipt != null) {
      await File(receipt).writeAsString('$error\n$stack');
    }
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
    const captureWindow = bool.fromEnvironment('VESPER_MACOS_CAPTURE_WINDOW');
    final frame = await player.snapshots.firstWhere(
      (snapshot) =>
          snapshot.hasVideoSurface &&
          (captureWindow ||
              snapshot.playbackDiagnostics?.firstFrame?.kind ==
                  expectedFrame) &&
          snapshot.videoPresentation != null &&
          snapshot.timeline.positionMs > 0 &&
          snapshot.muted &&
          snapshot.volume == 0.37,
    );
    await player.pause();
    if (captureWindow) {
      await verifyTestPatternInWindow();
    }
    await player.setMuted(false);
    final restored = player.snapshot;
    if (restored.muted || restored.volume != 0.37) {
      await player.snapshots.firstWhere((s) => !s.muted && s.volume == 0.37);
    }
    final picture = frame.videoPresentation!;
    final observed =
        'Release playback: ${picture.displayWidth.toInt()}x'
        '${picture.displayHeight.toInt()}, ${frame.timeline.positionMs} ms, '
        '${captureWindow ? 'captured test pattern' : expectedFrame.name}, '
        'session volume 0.37 retained after unmute.';
    final receipt = Platform.environment['VESPER_CONSUMER_RECEIPT'];
    if (receipt != null) {
      await File(receipt).writeAsString(observed);
    }
    stdout.writeln(observed);
  } finally {
    await controller?.dispose();
    await directory.delete(recursive: true);
  }
}

/// The generated macOS consumer displays the FFmpeg test pattern in its own window.
Future<void> verifyTestPatternInWindow() async {
  const window = MethodChannel('vesper.preview/window');
  final bytes = await window.invokeMethod<Uint8List>('capturePNG');
  if (bytes == null) throw StateError('Missing window capture');
  final codec = await ui.instantiateImageCodec(bytes);
  try {
    final image = (await codec.getNextFrame()).image;
    try {
      final rgba = await image.toByteData(format: ui.ImageByteFormat.rawRgba);
      if (rgba == null) throw StateError('Missing window pixels');
      var sampled = 0;
      var colored = 0;
      for (var y = image.height ~/ 4; y < 3 * image.height ~/ 4; y += 6) {
        for (var x = image.width ~/ 4; x < 3 * image.width ~/ 4; x += 6) {
          final i = 4 * (image.width * y + x);
          final r = rgba.getUint8(i),
              g = rgba.getUint8(i + 1),
              b = rgba.getUint8(i + 2);
          if ((r - g).abs() > 40 || (g - b).abs() > 40) {
            colored++;
          }
          sampled++;
        }
      }
      if (sampled == 0 || colored * 5 < sampled) {
        throw StateError(
          'Expected color bars in the window, found $colored of $sampled samples',
        );
      }
    } finally {
      image.dispose();
    }
  } finally {
    codec.dispose();
  }
}
