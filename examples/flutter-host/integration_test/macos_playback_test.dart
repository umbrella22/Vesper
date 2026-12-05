import 'dart:async';
import 'dart:io';

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:vesper_player/vesper_player.dart';

import 'macos_media_fixture.dart';

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  testWidgets('desktop exposes optional system controls before opening media', (
    tester,
  ) async {
    final controller = await VesperPlayerController.create();
    addTearDown(controller.dispose);
    expect(controller.capabilities.supportsPlaybackStallPolicy, isFalse);
    expect(controller.capabilities.supportsSystemPlayback, isFalse);
    expect(
      await controller.getSystemPlaybackPermissionStatus(),
      VesperSystemPlaybackPermissionStatus.notRequired,
    );
    expect(
      await controller.requestSystemPlaybackPermissions(),
      VesperSystemPlaybackPermissionStatus.notRequired,
    );
    final pip = await controller.isPictureInPictureAvailable();
    expect(pip.isAvailable, isFalse);
    expect(
      pip.error?.code,
      VesperPictureInPictureErrorCode.pictureInPictureNotSupported,
    );
    for (var i = 0; i < 2; i++) {
      await controller.setPictureInPictureConfiguration(
        const VesperPictureInPictureConfiguration(enabled: false),
      );
      await controller.clearSystemPlayback();
    }
    await expectLater(
      VesperPlayerPlatform.instance.setPictureInPictureConfiguration(
        controller.playerId,
        const VesperPictureInPictureConfiguration(enabled: true),
      ),
      throwsA(isA<VesperUnsupportedError>()),
    );
  }, skip: !Platform.isMacOS);

  testWidgets(
    'desktop session survives view reattachment and superseded opens',
    (tester) async {
      final fixture = await macosTrackFixturePath();
      final source = VesperPlayerSource.local(
        uri: Uri.file(fixture).toString(),
        label: 'Local fixture',
      );
      final controller = await VesperPlayerController.create(
        initialSource: source,
      );
      addTearDown(controller.dispose);
      final firstFrames = <VesperFirstFrameObservation>[];
      final subscription = controller.events.listen((event) {
        if (event is VesperPlayerFirstFrameEvent) {
          firstFrames.add(event.observation);
        }
      });
      addTearDown(subscription.cancel);
      VesperVideoSurfaceGeometry? geometry;
      Widget stage() => Directionality(
        textDirection: TextDirection.ltr,
        child: VesperPlayerView(
          controller: controller,
          onGeometryChanged: (value) => geometry = value,
        ),
      );
      await tester.pumpWidget(stage());
      expect(controller.capabilities.supportsSessionVolume, isTrue);
      await controller.setVolume(0.35);
      await controller.setMuted(true);
      await controller.initialize();
      Future<void> waitFor(bool Function() condition) async {
        final watch = Stopwatch()..start();
        while (!condition() && watch.elapsed < const Duration(seconds: 8)) {
          await tester.pump(const Duration(milliseconds: 80));
        }
        expect(condition(), isTrue);
      }

      await waitFor(
        () => geometry != null && controller.snapshot.hasVideoSurface,
      );
      expect(
        controller.snapshot.backendFamily,
        VesperPlayerBackendFamily.macosFfi,
      );
      await waitFor(
        () => controller.snapshot.muted && controller.snapshot.volume == 0.35,
      );
      await controller.setVolume(0.55);
      await controller.refresh();
      await waitFor(
        () => controller.snapshot.muted && controller.snapshot.volume == 0.55,
      );
      await controller.setMuted(false);
      await waitFor(
        () => !controller.snapshot.muted && controller.snapshot.volume == 0.55,
      );
      await expectLater(controller.setVolume(double.nan), throwsArgumentError);
      await expectLater(controller.setVolume(1.1), throwsArgumentError);
      expect(controller.snapshot.trackCatalog.audioTracks, hasLength(2));
      final audio = controller.snapshot.trackCatalog.audioTracks.last.id;
      final sub = controller.snapshot.trackCatalog.subtitleTracks.single.id;
      await controller.setAudioTrackSelection(
        VesperTrackSelection.track(audio),
      );
      await controller.setSubtitleTrackSelection(
        VesperTrackSelection.track(sub),
      );
      await waitFor(
        () =>
            controller.snapshot.trackSelection.audio.trackId == audio &&
            controller.snapshot.trackSelection.effectiveSubtitleTrackId == sub,
      );
      await controller.setSubtitleTrackSelection(
        const VesperTrackSelection.disabled(),
      );
      await controller.setPlaybackRate(1.25);
      await controller.play();
      await waitFor(() => controller.snapshot.timeline.positionMs > 0);
      final initialEpoch =
          controller.snapshot.playbackDiagnostics!.playbackEpoch;
      VesperFirstFrameObservation? first;
      if (captureMacosWindow) {
        await waitFor(() => controller.snapshot.videoPresentation != null);
      } else {
        await waitFor(
          () =>
              controller.snapshot.hdrOutput?.state == VesperHdrOutputState.sdr,
        );
        await waitFor(() => firstFrames.isNotEmpty);
        first = firstFrames.single;
        expect(
          first.kind,
          VesperFirstFrameObservationKind.metalDrawablePresented,
        );
        expect(
          first.playbackEpoch,
          controller.snapshot.playbackDiagnostics!.playbackEpoch,
        );
        expect(first.elapsedSinceLoadStartMs, greaterThanOrEqualTo(0));
        expect(
          controller.snapshot.playbackDiagnostics!.firstFrame!.toMap(),
          first.toMap(),
        );
      }
      // A view-only snapshot must carry at least the last sampled media time.
      // Use a distinct viewport to identify its native event.
      await tester.pump(const Duration(milliseconds: 300));
      final sampled = await VesperPlayerPlatform.instance.sampleTimeline(
        controller.playerId,
      );
      expect(sampled!.positionMs, greaterThan(0));
      const viewport = VesperPlayerViewport(
        left: 7,
        top: 11,
        width: 320,
        height: 180,
      );
      final viewUpdate = controller.snapshots.firstWhere(
        (s) =>
            s.viewport?.left == viewport.left &&
            s.viewport?.top == viewport.top,
      );
      await controller.updateViewport(viewport);
      final reported = await viewUpdate.timeout(const Duration(seconds: 4));
      expect(
        reported.timeline.positionMs,
        greaterThanOrEqualTo(sampled.positionMs),
        reason: 'updating the viewport rolled back the playback clock',
      );
      final attachedGeneration =
          controller.snapshot.hdrOutput?.outputGeneration;
      await controller.seekToRatio(0.5);
      await waitFor(() => controller.snapshot.timeline.displayedRatio! >= 0.48);
      await controller.pause();
      await tester.pumpWidget(const SizedBox.shrink());
      await waitFor(() => !controller.snapshot.hasVideoSurface);
      expect(
        controller.snapshot.hdrOutput?.state,
        VesperHdrOutputState.unknown,
      );
      geometry = null;
      await tester.pumpWidget(stage());
      await waitFor(
        () => geometry != null && controller.snapshot.hasVideoSurface,
      );
      if (captureMacosWindow) {
        await waitFor(() => controller.snapshot.videoPresentation != null);
      } else {
        await waitFor(
          () =>
              controller.snapshot.hdrOutput?.state == VesperHdrOutputState.sdr,
        );
        expect(
          controller.snapshot.hdrOutput!.outputGeneration!,
          greaterThan(attachedGeneration!),
        );
        expect(firstFrames, hasLength(1));
        expect(
          controller.snapshot.playbackDiagnostics!.firstFrame!.toMap(),
          first!.toMap(),
        );
      }

      final server = await HttpServer.bind(InternetAddress.loopbackIPv4, 0);
      addTearDown(() => server.close(force: true));
      final received = StreamIterator(server);
      addTearDown(received.cancel);
      final slow = VesperPlayerSource.remote(
        uri: 'http://127.0.0.1:${server.port}/slow.mp4',
      );
      Future<Object?> delayedOpen() => controller
          .selectSource(slow)
          .then<Object?>((_) => null, onError: (Object error) => error);
      final obsolete = delayedOpen();
      expect(
        await received.moveNext().timeout(const Duration(seconds: 8)),
        isTrue,
      );
      await waitFor(
        () =>
            controller.snapshot.playbackDiagnostics!.playbackEpoch >
            initialEpoch,
      );
      final supersededEpoch =
          controller.snapshot.playbackDiagnostics!.playbackEpoch;
      expect(controller.snapshot.playbackDiagnostics!.firstFrame, isNull);
      await controller.setVolume(0.25);
      await controller.setMuted(true);
      final replacement = controller.selectSource(source);
      await controller.pause();
      await replacement;
      final failure = await obsolete.timeout(const Duration(seconds: 8));
      expect(
        failure,
        isA<VesperPlayerCommandException>().having(
          (e) => e.isObsolete,
          'obsolete',
          true,
        ),
      );
      await waitFor(
        () =>
            controller.snapshot.sourceLabel == 'Local fixture' &&
            controller.snapshot.playbackState == VesperPlaybackState.paused,
      );
      expect(controller.snapshot.volume, 0.25);
      expect(controller.snapshot.muted, isTrue);
      if (captureMacosWindow) {
        await waitFor(() => controller.snapshot.videoPresentation != null);
      } else {
        await waitFor(() => firstFrames.length >= 2);
        expect(firstFrames, hasLength(2));
        expect(firstFrames.last.playbackEpoch, greaterThan(supersededEpoch));
        expect(
          controller.snapshot.playbackDiagnostics!.firstFrame!.toMap(),
          firstFrames.last.toMap(),
        );
      }
      await controller.setMuted(false);
      await waitFor(
        () => !controller.snapshot.muted && controller.snapshot.volume == 0.25,
      );
      expect(controller.snapshot.lastError, isNull);
      await received.current.response.close();

      final abandoned = delayedOpen();
      expect(
        await received.moveNext().timeout(const Duration(seconds: 8)),
        isTrue,
      );
      await tester.pumpWidget(const SizedBox.shrink());
      await controller.dispose();
      expect(
        await abandoned.timeout(const Duration(seconds: 8)),
        isA<VesperPlayerCommandException>(),
      );
      await received.current.response.close();
    },
    skip: !Platform.isMacOS || macosTrackFixture.isEmpty,
  );
}
