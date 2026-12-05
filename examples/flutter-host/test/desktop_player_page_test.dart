import 'dart:async';

import 'package:flutter/services.dart';
import 'package:flutter_host/src/desktop/desktop_theme.dart';
import 'package:flutter_host/src/player/desktop_player_page.dart';
import 'package:flutter_host/src/player/desktop_transport.dart';
import 'package:flutter_host/src/shell/desktop_url_dialog.dart';
import 'package:flutter_host/src/shell/example_host_strings.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:vesper_player/vesper_player.dart';

void main() {
  const pickerChannel = MethodChannel(
    'io.github.umbrella22.vesper.example.flutter_host/media_picker',
  );

  late VesperPlayerPlatform previousPlatform;
  late _FakeDesktopPlatform fakePlatform;

  setUp(() {
    previousPlatform = VesperPlayerPlatform.instance;
    fakePlatform = _FakeDesktopPlatform();
    VesperPlayerPlatform.instance = fakePlatform;
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(pickerChannel, (call) async {
          if (call.method == 'readRecent') return <Object?>[];
          return null;
        });
  });

  tearDown(() {
    VesperPlayerPlatform.instance = previousPlatform;
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(pickerChannel, null);
  });

  testWidgets('DesktopPlayerPage renders Screening Room home and library', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(1280, 800);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);

    await tester.pumpWidget(
      MaterialApp(
        builder: (context, child) => ExampleHostStringsScope(
          strings: ExampleHostStrings.en,
          child: child ?? const SizedBox.shrink(),
        ),
        home: const DesktopPlayerPage(),
      ),
    );
    await tester.pumpAndSettle();

    final scaffold = tester.widget<Scaffold>(find.byType(Scaffold));
    expect(scaffold.backgroundColor, DesktopCinemaColors.canvasBg);
    expect(find.text('Vesper'), findsOneWidget);
    expect(find.text('Screening Room'), findsOneWidget);
    expect(find.text('Open media'), findsOneWidget);
    expect(find.text('Featured streams'), findsOneWidget);
    expect(find.text('HLS demo'), findsOneWidget);

    await tester.tap(find.text('Library'));
    await tester.pumpAndSettle();
    expect(
      find.byKey(const ValueKey<String>('desktop-library-home')),
      findsOneWidget,
    );
    await tester.tap(
      find.byKey(const ValueKey<String>('desktop-library-collection-vod')),
    );
    await tester.pumpAndSettle();
    expect(
      find.byKey(const ValueKey<String>('desktop-library-detail-vod')),
      findsOneWidget,
    );
  });

  testWidgets('desktopUrlDialog validates and returns valid URL', (
    tester,
  ) async {
    String? submitted;
    await tester.pumpWidget(
      MaterialApp(
        builder: (context, child) => ExampleHostStringsScope(
          strings: ExampleHostStrings.en,
          child: child ?? const SizedBox.shrink(),
        ),
        home: Scaffold(
          body: Builder(
            builder: (context) => TextButton(
              onPressed: () async {
                submitted = await desktopUrlDialog(
                  context,
                  ExampleHostText.desktopOpenLink,
                );
              },
              child: const Text('Open'),
            ),
          ),
        ),
      ),
    );

    await tester.tap(find.text('Open'));
    await tester.pumpAndSettle();

    await tester.enterText(find.byType(TextField), 'invalid-url');
    await tester.tap(find.widgetWithText(FilledButton, 'Open link'));
    await tester.pumpAndSettle();
    expect(
      find.text('The URL must start with http:// or https://.'),
      findsOneWidget,
    );

    await tester.enterText(
      find.byType(TextField),
      'https://example.com/movie.m3u8',
    );
    await tester.tap(find.widgetWithText(FilledButton, 'Open link'));
    await tester.pumpAndSettle();
    expect(submitted, 'https://example.com/movie.m3u8');
  });

  testWidgets('DesktopTransport renders cinema HUD and dispatches controls', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(1280, 720);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);

    final controller = await VesperPlayerController.create();
    addTearDown(controller.dispose);
    var fullscreenToggled = false;

    await tester.pumpWidget(
      MaterialApp(
        theme: buildDesktopCinemaTheme(),
        builder: (context, child) => ExampleHostStringsScope(
          strings: ExampleHostStrings.en,
          child: child ?? const SizedBox.shrink(),
        ),
        home: Scaffold(
          body: DesktopTransport(
            player: controller,
            title: 'Apollo 11.mp4',
            queueCount: 2,
            onError: (_) {},
            onToggleFullscreen: () => fullscreenToggled = true,
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text('Apollo 11.mp4'), findsOneWidget);
    expect(find.text('1x'), findsOneWidget);
    expect(find.text('00:30'), findsOneWidget);
    expect(find.text('02:00'), findsOneWidget);

    await tester.tap(find.text('1x'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('1.5x'));
    await tester.pumpAndSettle();
    expect(fakePlatform.lastRate, 1.5);

    await tester.tap(find.byTooltip('Volume'));
    await tester.pumpAndSettle();
    await tester.tap(find.byType(Slider));
    await tester.pump();
    expect(fakePlatform.lastVolume, closeTo(0.5, 0.02));
    await tester.tap(find.byTooltip('Mute'));
    await tester.pump();
    expect(fakePlatform.lastMuted, isTrue);
    await tester.tapAt(const Offset(10, 100));
    await tester.pumpAndSettle();

    await tester.tap(find.byIcon(Icons.fullscreen_rounded));
    await tester.pump();
    expect(fullscreenToggled, isTrue);
  });
}

final class _FakeDesktopPlatform extends VesperPlayerPlatform {
  double? lastRate;
  double? lastVolume;
  bool? lastMuted;

  @override
  Future<VesperPlatformCreateResult> createPlayer({
    VesperPlayerSource? initialSource,
    VesperPlayerRenderSurfaceKind renderSurfaceKind =
        VesperPlayerRenderSurfaceKind.auto,
    VesperPlaybackResiliencePolicy resiliencePolicy =
        const VesperPlaybackResiliencePolicy(),
    VesperTrackPreferencePolicy trackPreferencePolicy =
        const VesperTrackPreferencePolicy(),
    VesperPreloadBudgetPolicy preloadBudgetPolicy =
        const VesperPreloadBudgetPolicy(),
    bool keepScreenOnDuringPlayback = true,
    VesperBenchmarkConfiguration benchmarkConfiguration =
        const VesperBenchmarkConfiguration.disabled(),
    VesperSourceNormalizerConfiguration sourceNormalizerConfiguration =
        const VesperSourceNormalizerConfiguration(),
    VesperFrameProcessorConfiguration frameProcessorConfiguration =
        const VesperFrameProcessorConfiguration(),
    VesperNativeFramePipelineConfiguration nativeFramePipelineConfiguration =
        const VesperNativeFramePipelineConfiguration(),
  }) async => VesperPlatformCreateResult(
    playerId: 'desktop-test',
    snapshot: const VesperPlayerSnapshot.initial().copyWith(
      playbackState: VesperPlaybackState.paused,
      capabilities: const VesperPlayerCapabilities(supportsSessionVolume: true),
      timeline: const VesperTimeline(
        kind: VesperTimelineKind.vod,
        isSeekable: true,
        positionMs: 30000,
        durationMs: 120000,
      ),
      trackCatalog: const VesperTrackCatalog(
        tracks: <VesperMediaTrack>[
          VesperMediaTrack(
            id: 'a1',
            kind: VesperMediaTrackKind.audio,
            label: 'English',
          ),
          VesperMediaTrack(
            id: 's1',
            kind: VesperMediaTrackKind.subtitle,
            label: 'Chinese',
          ),
        ],
      ),
    ),
  );

  @override
  Stream<VesperPlayerEvent> eventsFor(String playerId) => const Stream.empty();

  @override
  Future<void> setPlaybackRate(String playerId, double rate) async {
    lastRate = rate;
  }

  @override
  Future<void> setVolume(String playerId, double volume) async {
    lastVolume = volume;
  }

  @override
  Future<void> setMuted(String playerId, bool muted) async {
    lastMuted = muted;
  }

  @override
  Future<void> updateViewport(
    String playerId,
    VesperPlayerViewport viewport,
  ) async {}

  @override
  Future<void> clearViewport(String playerId) async {}

  @override
  Future<void> dispose(String playerId) async {}

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}
