import 'dart:async';
import 'dart:io';
import 'dart:typed_data';

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:vesper_player/vesper_player.dart';

import 'macos_media_fixture.dart';

const fixturePath = String.fromEnvironment('VESPER_MACOS_DASH_FIXTURE');
const audioFixturePath = String.fromEnvironment(
  'VESPER_MACOS_DASH_AUDIO_FIXTURE',
);

String segmentBase(Uint8List bytes) {
  final boxes = ByteData.sublistView(bytes);
  var sidx = 0;
  while (sidx + 8 <= bytes.length &&
      String.fromCharCodes(bytes, sidx + 4, sidx + 8) != 'sidx') {
    final length = boxes.getUint32(sidx);
    expect(length, greaterThanOrEqualTo(8));
    sidx += length;
  }
  expect(sidx + 8, lessThanOrEqualTo(bytes.length));
  final end = sidx + boxes.getUint32(sidx) - 1;
  return '<SegmentBase indexRange="$sidx-$end"><Initialization range="0-${sidx - 1}"/></SegmentBase>';
}

Future<void> serveRange(HttpRequest request, Uint8List bytes) async {
  final range = request.headers.value(HttpHeaders.rangeHeader);
  final start = int.parse(RegExp(r'^bytes=(\d+)-$').firstMatch(range!)![1]!);
  final response = request.response;
  if (start >= bytes.length) {
    response.statusCode = HttpStatus.requestedRangeNotSatisfiable;
    response.headers.set('Content-Range', 'bytes */${bytes.length}');
  } else {
    response.statusCode = HttpStatus.partialContent;
    response.headers.set(
      'Content-Range',
      'bytes $start-${bytes.length - 1}/${bytes.length}',
    );
    response.contentLength = bytes.length - start;
    response.add(Uint8List.sublistView(bytes, start));
  }
  try {
    await response.close();
  } on IOException {
    // Healthy playback can cancel prefetches during source replacement.
  }
}

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();
  testWidgets(
    'local DASH preserves opaque IDs, scopes headers and cancels a pending track switch',
    (tester) async {
      final videoFile = File(await macosTrackFixturePath(fixturePath));
      final bytes = await videoFile.readAsBytes();
      final media = await HttpServer.bind(InternetAddress.loopbackIPv4, 0);
      final redirect = await HttpServer.bind(InternetAddress.loopbackIPv4, 0);
      final origin = 'http://127.0.0.1:${redirect.port}';
      final cdn = 'http://127.0.0.1:${media.port}';
      const header = 'https://media.example';
      final forwarded = <String?>[];
      final redirected = <String?>[];
      final mirrors = <String?>[];
      final release = Completer<void>();
      var pending = Completer<void>();
      addTearDown(() async {
        release.complete();
        await redirect.close(force: true);
        await media.close(force: true);
      });
      redirect.listen((request) async {
        forwarded.add(request.headers.value('origin'));
        if (request.uri.path == '/slow') {
          if (!pending.isCompleted) pending.complete();
          await release.future;
          request.response.statusCode = HttpStatus.serviceUnavailable;
        } else {
          request.response.statusCode = HttpStatus.temporaryRedirect;
          request.response.headers.set('Location', '$cdn/rejected');
        }
        try {
          await request.response.close();
        } on IOException {
          // The controller may have retired the request.
        }
      });
      media.listen((request) async {
        if (request.uri.path == '/rejected') {
          redirected.add(request.headers.value('origin'));
          request.response.statusCode = HttpStatus.forbidden;
          await request.response.close();
          return;
        }
        mirrors.add(request.headers.value('origin'));
        await serveRange(request, bytes);
      });
      final temp = await Directory.systemTemp.createTemp('vesper-dash-');
      addTearDown(() => temp.delete(recursive: true));
      final manifest = await File('${temp.path}/test.mpd').writeAsString('''
        <MPD type="static" mediaPresentationDuration="PT8S"><Period start="PT0S">
          <AdaptationSet mimeType="video/mp4" codecs="avc1">
            ${segmentBase(bytes)}
            <Representation id="video/1&amp;main"><BaseURL>$origin/first</BaseURL><BaseURL>$cdn/main</BaseURL></Representation>
            <Representation id="slow"><BaseURL>$origin/slow</BaseURL></Representation>
          </AdaptationSet>
        </Period></MPD>''');
      final dash = VesperPlayerSource.localDash(
        uri: manifest.uri.toString(),
        headers: const {'Origin': header},
      );
      final controller = await VesperPlayerController.create(
        initialSource: dash,
      );
      addTearDown(controller.dispose);
      await tester.pumpWidget(
        Directionality(
          textDirection: TextDirection.ltr,
          child: VesperPlayerView(controller: controller),
        ),
      );
      await controller.initialize();
      await controller.setMuted(true);
      Future<void> presented() async {
        final clock = Stopwatch()..start();
        bool ready() => captureMacosWindow
            ? controller.snapshot.hasVideoSurface &&
                  controller.snapshot.videoPresentation != null
            : controller.snapshot.hdrOutput?.evidence ==
                  'metalDrawablePresented';
        while (!ready() && clock.elapsed < const Duration(seconds: 8)) {
          await tester.pump(const Duration(milliseconds: 50));
        }
        expect(ready(), isTrue);
      }

      final obsolete = isA<VesperPlayerCommandException>().having(
        (e) => e.isObsolete,
        'obsolete',
        isTrue,
      );
      Future<Object?> resultOf(Future<void> call) =>
          call.then<Object?>((_) => null, onError: (Object error) => error);
      const limit = Duration(seconds: 5);
      for (final disposing in [false, true]) {
        await presented();
        expect(controller.snapshot.effectiveVideoTrackId, 'video/1&main');
        expect(controller.snapshot.trackCatalog.videoTracks.map((t) => t.id), [
          'video/1&main',
          'slow',
        ]);
        pending = Completer<void>();
        final switchResult = resultOf(
          controller.setVideoTrackSelection(
            const VesperTrackSelection.track('slow'),
          ),
        );
        await pending.future.timeout(limit);
        final queued = resultOf(controller.setVolume(0.1));
        if (disposing) {
          await controller.dispose().timeout(limit);
        } else {
          await controller
              .selectSource(
                VesperPlayerSource.local(uri: videoFile.uri.toString()),
              )
              .timeout(limit);
        }
        expect(await switchResult.timeout(limit), obsolete);
        expect(await queued.timeout(limit), obsolete);
        if (!disposing) {
          await presented();
          expect(
            controller.snapshot.capabilities.supportsDashManifestTrackCatalog,
            isFalse,
          );
          expect(controller.snapshot.volume, 1.0);
          await controller.selectSource(dash);
        }
      }
      expect(forwarded, isNotEmpty);
      expect(forwarded, everyElement(header));
      expect(redirected, isNotEmpty);
      expect(redirected, everyElement(isNull));
      expect(mirrors, isNotEmpty);
      expect(mirrors, everyElement(header));
    },
    skip: !Platform.isMacOS || fixturePath.isEmpty,
  );

  testWidgets(
    'an audio-only DASH source plays, seeks and switches tracks between video loads',
    (tester) async {
      final audioFile = File(await macosTrackFixturePath(audioFixturePath));
      final bytes = await audioFile.readAsBytes();
      final server = await HttpServer.bind(InternetAddress.loopbackIPv4, 0);
      addTearDown(() => server.close(force: true));
      final paths = <String>[];
      server.listen((request) async {
        paths.add(request.uri.path);
        await serveRange(request, bytes);
      });
      final cdn = 'http://127.0.0.1:${server.port}';
      final base = segmentBase(bytes);
      final directory = await Directory.systemTemp.createTemp(
        'vesper-audio-dash-',
      );
      addTearDown(() => directory.delete(recursive: true));
      final caption = await File(
        '${directory.path}/caption.vtt',
      ).writeAsString('WEBVTT\n\n00:00:01.000 --> 00:00:06.000\nCaption\n');
      final manifest = await File('${directory.path}/listen.mpd').writeAsString(
        '''
        <MPD type="static" mediaPresentationDuration="PT10S"><Period>
          <AdaptationSet mimeType="audio/mp4" codecs="mp4a.40.2">$base
            <Representation id="alternate"><BaseURL>$cdn/alternate</BaseURL></Representation>
          </AdaptationSet>
          <AdaptationSet mimeType="audio/mp4" codecs="mp4a.40.2">$base<Role value="main"/>
            <Representation id="audio/1&amp;main"><BaseURL>$cdn/main</BaseURL></Representation>
          </AdaptationSet>
        </Period></MPD>''',
      );
      final videoFile = File(await macosTrackFixturePath(fixturePath));
      final video = VesperPlayerSource.local(uri: videoFile.uri.toString());
      final controller = await VesperPlayerController.create(
        initialSource: video,
      );
      addTearDown(controller.dispose);
      final frames = <int>[];
      final sub = controller.events.listen((event) {
        if (event is VesperPlayerFirstFrameEvent) {
          frames.add(event.observation.playbackEpoch);
        }
      });
      addTearDown(sub.cancel);
      await tester.pumpWidget(
        Directionality(
          textDirection: TextDirection.ltr,
          child: VesperPlayerView(controller: controller),
        ),
      );
      Future<void> until(String step, bool Function() check) async {
        final clock = Stopwatch()..start();
        while (!check() && clock.elapsed < const Duration(seconds: 8)) {
          await tester.pump(const Duration(milliseconds: 50));
        }
        expect(check(), isTrue, reason: step);
      }

      await controller.setMuted(true);
      await controller.initialize();
      bool videoReady(int count) => captureMacosWindow
          ? controller.snapshot.hasVideoSurface &&
                controller.snapshot.videoPresentation != null
          : frames.length == count;
      await until('first video frame', () => videoReady(1));
      final initialEpoch =
          controller.snapshot.playbackDiagnostics!.playbackEpoch;
      final initialFrameCount = frames.length;
      final embeddedId = controller.snapshot.effectiveVideoTrackId!;
      final captions = [
        for (var i = 0; i < 10; i++)
          VesperExternalSubtitleSource(
            id: i == 7 ? embeddedId : 'cc$i',
            uri: caption.uri.toString(),
            mimeType: VesperExternalSubtitleSource.mimeWebvtt,
            isDefault: i == 9,
          ),
      ];
      await controller.selectSource(
        VesperPlayerSource.localDash(
          uri: manifest.uri.toString(),
          headers: const {'Accept': 'audio/mp4'},
          externalSubtitles: captions,
        ),
      );
      const mainId = 'audio/1&main';
      await until(
        'main audio selected',
        () => controller.snapshot.trackSelection.audio.trackId == mainId,
      );
      final audio = controller.snapshot;
      expect(audio.capabilities.supportsDashManifestTrackCatalog, isTrue);
      expect(audio.trackCatalog.audioTracks.map((t) => t.id), [
        'alternate',
        mainId,
      ]);
      expect(audio.trackCatalog.videoTracks, isEmpty);
      expect(audio.subtitleState.advertisedTrackCount, 10);
      expect(audio.subtitleState.selectableTrackCount, 8);
      expect(audio.trackSelection.effectiveSubtitleTrackId, 'cc9');
      expect(audio.subtitleState.catalogError?.trackId, embeddedId);
      expect(audio.subtitleState.catalogError?.retriable, isFalse);
      expect(audio.effectiveVideoTrackId, isNull);
      expect(
        audio.playbackDiagnostics!.playbackEpoch,
        greaterThan(initialEpoch),
      );
      expect(paths.toSet(), {'/main'});
      await controller.play();
      await until(
        'audio clock advances',
        () => controller.snapshot.timeline.positionMs > 200,
      );
      await controller.setAudioTrackSelection(
        const VesperTrackSelection.track('alternate'),
      );
      await until(
        'alternate audio selected',
        () => controller.snapshot.trackSelection.audio.trackId == 'alternate',
      );
      expect(paths, contains('/alternate'));
      await controller.setAudioTrackSelection(
        const VesperTrackSelection.auto(),
      );
      await until(
        'main audio restored',
        () => controller.snapshot.trackSelection.audio.trackId == mainId,
      );
      await controller.pause();
      await controller.seekToRatio(0.5);
      await until('paused audio seek', () {
        final s = controller.snapshot;
        return s.playbackState == VesperPlaybackState.paused &&
            (s.timeline.positionMs - s.timeline.durationMs! * 0.5).abs() < 350;
      });
      expect(controller.snapshot.playbackDiagnostics!.firstFrame, isNull);
      expect(controller.snapshot.hdrOutput?.evidence, isNull);
      expect(frames, hasLength(initialFrameCount));
      await controller.selectSource(
        VesperPlayerSource.local(uri: video.uri, externalSubtitles: captions),
      );
      await until('new video frame', () => videoReady(2));
      expect(controller.snapshot.effectiveVideoTrackId, 'mpv/$embeddedId');
      expect(
        controller.snapshot.subtitleState.catalogError?.trackId,
        embeddedId,
      );
      expect(
        controller.snapshot.playbackDiagnostics!.playbackEpoch,
        greaterThan(audio.playbackDiagnostics!.playbackEpoch),
      );
      if (!captureMacosWindow) {
        expect(
          frames.last,
          greaterThan(audio.playbackDiagnostics!.playbackEpoch),
        );
        expect(
          controller.snapshot.hdrOutput?.evidence,
          'metalDrawablePresented',
        );
      }
    },
    skip: !Platform.isMacOS || fixturePath.isEmpty || audioFixturePath.isEmpty,
  );
}
