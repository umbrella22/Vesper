import 'dart:async';
import 'dart:io';

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:vesper_player/vesper_player.dart';

import 'macos_media_fixture.dart';

const _windowOcr = bool.fromEnvironment('VESPER_MACOS_WINDOW_OCR');
const _window = MethodChannel('vesper.preview/window');
const _srt = '1\n00:00:00,000 --> 00:01:00,000\nORANGE RIVER\n';
const _vtt = 'WEBVTT\n\n00:00:00.000 --> 00:01:00.000\nSILVER MOON\n';
const _ass = '''[Script Info]
ScriptType: v4.00+
PlayResX: 384
PlayResY: 216
[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: Default,Arial,24,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,0,2,10,10,10,1
[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
Dialogue: 0,0:00:00.00,0:01:00.00,Default,,0,0,0,,GREEN MEADOW
''';

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();
  testWidgets('authenticated playback and source-scoped subtitle tracks', (
    tester,
  ) async {
    final file = File(await macosTrackFixturePath());
    final media = await file.readAsBytes();
    final temp = await Directory.systemTemp.createTemp('vesper-sidecars-');
    addTearDown(() => temp.delete(recursive: true));
    final local = await File('${temp.path}/local.ass').writeAsString(_ass);
    final origin = await HttpServer.bind(InternetAddress.loopbackIPv4, 0);
    addTearDown(() => origin.close(force: true));
    final cdn = await HttpServer.bind(InternetAddress.loopbackIPv4, 0);
    addTearDown(() => cdn.close(force: true));
    Uri url(HttpServer server, String path) =>
        Uri.http('127.0.0.1:${server.port}', path);

    const mediaHeaders = {
      'Authorization': 'Bearer media',
      'X-Scope': 'media, "one"',
    };
    const srtHeaders = {'Authorization': 'Bearer srt', 'X-Scope': 'srt, "two"'};
    const vttHeaders = {'Authorization': 'Bearer vtt', 'X-Scope': 'vtt'};
    final requests = <String>[];
    final wrongHeaders = <String>[];
    final ranges = <int>[];
    final slowSubtitle = Completer<void>();
    final releaseSubtitle = Completer<void>();
    addTearDown(() {
      if (!releaseSubtitle.isCompleted) releaseSubtitle.complete();
    });

    void listen(HttpServer server) {
      server.listen((req) async {
        final path = req.uri.path;
        final response = req.response;
        final isCaption =
            path == '/media' &&
            req.headers.value('authorization') == srtHeaders['Authorization'];
        final expected = isCaption
            ? srtHeaders
            : switch (path) {
                '/media' || '/asset' || '/redirect-media' => mediaHeaders,
                '/caption' || '/sub.srt' => srtHeaders,
                '/redirect-caption' => vttHeaders,
                _ => const <String, String>{},
              };
        requests.add(path);
        try {
          if (req.headers.value('authorization') != expected['Authorization'] ||
              req.headers.value('x-scope') != expected['X-Scope']) {
            wrongHeaders.add(path);
            response.statusCode = HttpStatus.forbidden;
          } else if (path == '/media' || path == '/caption') {
            await response.redirect(
              url(
                origin,
                isCaption
                    ? '/caption'
                    : path == '/media'
                    ? '/asset'
                    : '/sub.srt',
              ),
            );
            return;
          } else if (path == '/redirect-caption' || path == '/redirect-media') {
            await response.redirect(
              url(cdn, path == '/redirect-caption' ? '/sub.vtt' : '/public'),
            );
            return;
          } else if (path == '/sub.vtt') {
            await response.redirect(url(origin, '/public.vtt'));
            return;
          } else if (path == '/slow') {
            if (!slowSubtitle.isCompleted) slowSubtitle.complete();
            await releaseSubtitle.future;
            response.write(_vtt);
          } else if (path == '/sub.srt' || path == '/public.vtt') {
            response.write(path == '/sub.srt' ? _srt : _vtt);
          } else if (path == '/missing') {
            response.statusCode = HttpStatus.forbidden;
          } else if (path == '/public' || path == '/clean') {
            // A progressive origin is also allowed to ignore Range and send 200.
            response.contentLength = media.length;
            response.add(media);
          } else {
            final range = req.headers.value(HttpHeaders.rangeHeader);
            final match = range == null
                ? null
                : RegExp(r'^bytes=(\d+)-$').firstMatch(range);
            final start = match == null ? 0 : int.parse(match[1]!);
            if (start >= media.length) {
              response.statusCode = HttpStatus.requestedRangeNotSatisfiable;
              response.headers.set('Content-Range', 'bytes */${media.length}');
            } else {
              // Short 206 responses exercise continuation as well as seeking.
              final end = match == null
                  ? media.length
                  : (start + 128 * 1024).clamp(0, media.length);
              if (match != null) {
                ranges.add(start);
                response.statusCode = HttpStatus.partialContent;
                response.headers.set(
                  'Content-Range',
                  'bytes $start-${end - 1}/${media.length}',
                );
              }
              response.contentLength = end - start;
              response.add(media.sublist(start, end));
            }
          }
          await response.close();
        } on IOException {
          // A replaced source can close a range request before the last write.
        }
      });
    }

    listen(origin);
    listen(cdn);

    const first = 'sub/1'; // An opaque Dart ID may resemble an embedded mpv ID.
    const second = 'Commentary / français';
    const third = 'local-ass';
    final source = VesperPlayerSource.remote(
      uri: url(origin, '/media').toString(),
      headers: mediaHeaders,
      externalSubtitles: [
        VesperExternalSubtitleSource(
          id: first,
          uri: url(origin, '/media').toString(),
          label: 'English',
          language: 'en',
          headers: srtHeaders,
          isDefault: true,
        ),
        VesperExternalSubtitleSource(
          id: second,
          uri: url(origin, '/redirect-caption').toString(),
          label: 'Commentary',
          language: 'fr',
          headers: vttHeaders,
          isForced: true,
          mimeType: VesperExternalSubtitleSource.mimeWebvtt,
        ),
        VesperExternalSubtitleSource(
          id: third,
          uri: local.uri.toString(),
          mimeType: VesperExternalSubtitleSource.mimeSsa,
        ),
        VesperExternalSubtitleSource(
          id: 'unavailable',
          uri: url(origin, '/missing').toString(),
        ),
      ],
    );
    final controller = await VesperPlayerController.create(
      initialSource: source,
    );
    addTearDown(controller.dispose);
    await tester.pumpWidget(
      Directionality(
        textDirection: TextDirection.ltr,
        child: VesperPlayerView(controller: controller),
      ),
    );

    Future<void> until(String description, bool Function() condition) async {
      final elapsed = Stopwatch()..start();
      while (!condition() && elapsed.elapsed < const Duration(seconds: 10)) {
        await tester.pump(const Duration(milliseconds: 70));
      }
      expect(condition(), isTrue, reason: description);
    }

    Future<void> see(String? expected) async {
      if (!_windowOcr) return;
      final elapsed = Stopwatch()..start();
      var text = '';
      do {
        await tester.pump(const Duration(milliseconds: 120));
        text = (await _window.invokeMethod<String>(
          'visibleWords',
        ))!.toUpperCase();
        final seen = [
          'ORANGE RIVER',
          'SILVER MOON',
          'GREEN MEADOW',
        ].where(text.contains).toList();
        if (expected == null
            ? seen.isEmpty
            : seen.length == 1 && seen.single == expected) {
          debugPrint('Window subtitles: ${expected ?? "off"}');
          return;
        }
      } while (elapsed.elapsed < const Duration(seconds: 8));
      final screenshot = await _window.invokeMethod<Uint8List>('capturePNG');
      final evidence = File(
        '${Directory.systemTemp.path}/vesper-subtitle-window.png',
      );
      if (screenshot != null) await evidence.writeAsBytes(screenshot);
      fail(
        'Expected visible cue $expected. Window text was "$text". Screenshot: ${evidence.path}',
      );
    }

    Future<void> select(
      VesperTrackSelection selection,
      String? id,
      String? cue,
    ) async {
      await controller.setSubtitleTrackSelection(selection);
      await until(
        'confirmed subtitle $id',
        () => controller.snapshot.trackSelection.effectiveSubtitleTrackId == id,
      );
      await see(cue);
    }

    await controller.initialize();
    await controller.setMuted(true);
    await controller.play();
    await until(
      'video advances in the attached view',
      () =>
          controller.snapshot.hasVideoSurface &&
          controller.snapshot.timeline.positionMs > 300 &&
          (captureMacosWindow
              ? controller.snapshot.videoPresentation != null
              : controller.snapshot.hdrOutput?.state ==
                    VesperHdrOutputState.sdr),
    );
    await controller.pause();
    final tracks = controller.snapshot.trackCatalog.subtitleTracks;
    expect(tracks.map((t) => t.id).toSet(), hasLength(4));
    final english = tracks.singleWhere((t) => t.id == first);
    expect(
      [english.label, english.language, english.isDefault],
      ['English', 'en', true],
    );
    expect(tracks.singleWhere((t) => t.id == second).isForced, isTrue);
    expect(controller.snapshot.subtitleState.advertisedTrackCount, 5);
    expect(controller.snapshot.subtitleState.selectableTrackCount, 4);
    expect(
      controller.snapshot.subtitleState.catalogError?.trackId,
      'unavailable',
    );
    expect(controller.snapshot.trackSelection.effectiveSubtitleTrackId, first);
    await see('ORANGE RIVER');
    await select(
      const VesperTrackSelection.track(second),
      second,
      'SILVER MOON',
    );
    await select(
      const VesperTrackSelection.track(third),
      third,
      'GREEN MEADOW',
    );
    await select(const VesperTrackSelection.disabled(), null, null);
    await select(const VesperTrackSelection.auto(), first, 'ORANGE RIVER');
    expect(
      controller.snapshot.trackSelection.confirmedSubtitle.mode,
      VesperTrackSelectionMode.auto,
    );

    await controller.seekToRatio(0.65);
    await until(
      'authenticated seek',
      () => (controller.snapshot.timeline.displayedRatio ?? 0) > 0.6,
    );
    expect(ranges.any((offset) => offset > 0), isTrue);
    await controller.stop();
    await controller.play();
    await until(
      'stop/play reloads sidecars',
      () =>
          controller.snapshot.timeline.positionMs > 100 &&
          controller.snapshot.trackSelection.effectiveSubtitleTrackId ==
              first &&
          controller.snapshot.trackCatalog.subtitleTracks.length == 4,
    );

    final redirected = VesperPlayerSource.remote(
      uri: url(origin, '/redirect-media').toString(),
      headers: mediaHeaders,
    );
    await controller.selectSource(redirected);
    await controller.play();
    await until(
      'redirected media advances',
      () => controller.snapshot.timeline.positionMs > 100,
    );
    expect(controller.snapshot.trackCatalog.subtitleTracks, hasLength(1));
    expect(controller.snapshot.subtitleState.catalogError, isNull);
    expect(
      controller.snapshot.trackCatalog.subtitleTracks.single.id,
      isNot(second),
    );
    final previousErrorHandler = FlutterError.onError;
    final stale = isA<VesperSubtitleException>()
        .having((e) => e.code, 'code', 'subtitle_track_not_found')
        .having((e) => e.trackId, 'trackId', second);
    FlutterError.onError = (details) {
      if (!stale.matches(details.exception, {})) {
        previousErrorHandler?.call(details);
      }
    };
    try {
      await expectLater(
        controller.setSubtitleTrackSelection(
          const VesperTrackSelection.track(second),
        ),
        throwsA(stale),
      );
    } finally {
      FlutterError.onError = previousErrorHandler;
    }
    await controller.refresh();
    await until(
      'source-local subtitle error',
      () => controller.snapshot.subtitleState.selectionError?.trackId == second,
    );

    final pending = controller
        .selectSource(
          VesperPlayerSource.local(
            uri: file.uri.toString(),
            externalSubtitles: [
              VesperExternalSubtitleSource(
                id: 'late',
                uri: url(origin, '/slow').toString(),
              ),
            ],
          ),
        )
        .then<Object?>((_) => null, onError: (Object e) => e);
    await slowSubtitle.future.timeout(const Duration(seconds: 8));
    final clean = VesperPlayerSource.remote(
      uri: url(origin, '/clean').toString(),
    );
    await controller.selectSource(clean);
    releaseSubtitle.complete();
    expect(
      await pending,
      isA<VesperPlayerCommandException>().having(
        (e) => e.isObsolete,
        'obsolete',
        true,
      ),
    );
    await controller.play();
    await until(
      'replacement media advances',
      () => controller.snapshot.timeline.positionMs > 100,
    );
    expect(controller.snapshot.trackCatalog.subtitleTracks, hasLength(1));
    expect(controller.snapshot.lastError, isNull);
    expect(wrongHeaders, isEmpty);
    expect(
      requests.toSet(),
      containsAll([
        '/media',
        '/asset',
        '/caption',
        '/sub.srt',
        '/redirect-caption',
        '/sub.vtt',
        '/redirect-media',
        '/public',
        '/clean',
        '/slow',
        '/missing',
      ]),
    );
  }, skip: !Platform.isMacOS || macosTrackFixture.isEmpty);
}
