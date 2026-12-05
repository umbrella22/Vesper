import 'package:cupertino_ui/cupertino_ui.dart'
    show CupertinoLocalizations, DefaultCupertinoLocalizations;
import 'package:flutter/foundation.dart';
import 'package:flutter/semantics.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:vesper_player/vesper_player.dart';
import 'package:vesper_player_ui/vesper_player_ui.dart';

/// Loads the default Material copy for any locale so tests can exercise
/// non-English locales without depending on flutter_localizations.
class _AnyLocaleMaterialLocalizationsDelegate
    extends LocalizationsDelegate<MaterialLocalizations> {
  const _AnyLocaleMaterialLocalizationsDelegate();

  @override
  bool isSupported(Locale locale) => true;

  @override
  Future<MaterialLocalizations> load(Locale locale) =>
      DefaultMaterialLocalizations.load(locale);

  @override
  bool shouldReload(_AnyLocaleMaterialLocalizationsDelegate old) => false;
}

class _AnyLocaleCupertinoLocalizationsDelegate
    extends LocalizationsDelegate<CupertinoLocalizations> {
  const _AnyLocaleCupertinoLocalizationsDelegate();

  @override
  bool isSupported(Locale locale) => true;

  @override
  Future<CupertinoLocalizations> load(Locale locale) =>
      DefaultCupertinoLocalizations.load(locale);

  @override
  bool shouldReload(_AnyLocaleCupertinoLocalizationsDelegate old) => false;
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  late _FakeVesperPlayerPlatform platform;
  late VesperPlayerController controller;
  late _FakeDeviceControls deviceControls;
  final openedSheets = <VesperPlayerStageSheet>[];
  var fullscreenToggleCount = 0;

  setUp(() async {
    platform = _FakeVesperPlayerPlatform();
    VesperPlayerPlatform.instance = platform;
    controller = await VesperPlayerController.create();
    deviceControls = _FakeDeviceControls();
    openedSheets.clear();
    fullscreenToggleCount = 0;
  });

  Future<void> pumpStage(
    WidgetTester tester, {
    VesperPlayerStageSkin? skin,
    Widget? contentOverlay,
    VesperStageContentTapHandler? onContentTap,
    Widget? expandedControlBarLeading,
    VoidCallback? onNavigateBack,
    String? navigateBackSemanticLabel,
    Widget? topBarPrimaryAction,
    Widget? topBarSecondaryAction,
    VesperPlayerSnapshot? snapshot,
    VesperPlayerStageStrings? strings,
    Locale? locale,
    Widget Function(Widget stage)? wrapStage,
    bool keepControlsVisible = false,
    bool pictureInPicturePresentation = false,
    VesperStageControlLayout controlLayout = VesperStageControlLayout.compact,
    bool isFullscreen = false,
    Size stageSize = const Size(400, 240),
    bool insideVerticalScrollView = false,
    ScrollController? scrollController,
  }) async {
    addTearDown(() async {
      await tester.pumpWidget(const SizedBox.shrink());
      await controller.dispose();
    });

    final stage = Center(
      child: SizedBox(
        width: stageSize.width,
        height: stageSize.height,
        child: VesperPlayerStage(
          controller: controller,
          skin: skin,
          snapshot: snapshot ?? _playingSnapshot,
          controlLayout: controlLayout,
          isFullscreen: isFullscreen,
          deviceControls: deviceControls,
          contentOverlay: contentOverlay,
          onContentTap: onContentTap,
          expandedControlBarLeading: expandedControlBarLeading,
          onNavigateBack: onNavigateBack,
          navigateBackSemanticLabel: navigateBackSemanticLabel,
          topBarPrimaryAction: topBarPrimaryAction,
          topBarSecondaryAction: topBarSecondaryAction,
          keepControlsVisible: keepControlsVisible,
          pictureInPicturePresentation: pictureInPicturePresentation,
          strings: strings,
          onOpenSheet: openedSheets.add,
          onToggleFullscreen: () {
            fullscreenToggleCount += 1;
          },
        ),
      ),
    );

    final hosted = wrapStage?.call(stage) ?? stage;
    await tester.pumpWidget(
      MaterialApp(
        locale: locale,
        supportedLocales: const <Locale>[Locale('en'), Locale('zh')],
        localizationsDelegates: const <LocalizationsDelegate<Object>>[
          _AnyLocaleMaterialLocalizationsDelegate(),
          _AnyLocaleCupertinoLocalizationsDelegate(),
          DefaultWidgetsLocalizations.delegate,
        ],
        home: Scaffold(
          body: insideVerticalScrollView
              ? SingleChildScrollView(
                  controller: scrollController,
                  child: SizedBox(height: 900, child: hosted),
                )
              : hosted,
        ),
      ),
    );
    await tester.pump();
  }

  Future<void> tapControl(WidgetTester tester, Finder icon,
          {bool warnIfMissed = true}) =>
      tester.tap(
          find
              .ancestor(of: icon, matching: find.byType(VesperStageIconButton))
              .first,
          warnIfMissed: warnIfMissed);

  testWidgets(
      'empty stage taps still reach gestures while controls are visible',
      (tester) async {
    await pumpStage(tester);

    await tester.tapAt(const Offset(400, 300));
    await tester.pump(const Duration(milliseconds: 400));
    await tapControl(tester, find.byIcon(Icons.more_vert_rounded),
        warnIfMissed: false);

    expect(openedSheets, isEmpty);

    await tester.tapAt(const Offset(400, 300));
    await tester.pump(const Duration(milliseconds: 400));
    await tapControl(tester, find.byIcon(Icons.more_vert_rounded));

    expect(openedSheets, <VesperPlayerStageSheet>[
      VesperPlayerStageSheet.menu,
    ]);
  });

  bool controlsIgnoreInput(WidgetTester tester) => tester
      .widgetList<IgnorePointer>(find.ancestor(
        of: find.byType(VesperStageIconButton).first,
        matching: find.byType(IgnorePointer),
      ))
      .any((widget) => widget.ignoring);

  for (final portrait in <bool>[true, false]) {
    testWidgets('control hit padding consumes taps, portrait=$portrait',
        (tester) async {
      var contentTaps = 0;
      await pumpStage(tester,
          controlLayout: portrait
              ? VesperStageControlLayout.compact
              : VesperStageControlLayout.expanded, onContentTap: (_) {
        contentTaps += 1;
        return true;
      });
      final buttons = find.byType(VesperStageIconButton);
      for (final element in buttons.evaluate()) {
        final bounds = tester.getRect(find.byWidget(element.widget));
        expect(bounds.width, greaterThanOrEqualTo(48));
        expect(bounds.height, greaterThanOrEqualTo(48));
        // This transparent edge is outside the original 34/38 pixel circle.
        await tester.tapAt(bounds.centerLeft + const Offset(2, 0));
      }
      expect(platform.togglePauseCount, 1);
      expect(fullscreenToggleCount, 1);
      expect(
          openedSheets, <VesperPlayerStageSheet>[VesperPlayerStageSheet.menu]);

      if (!portrait) {
        final pills = find.byType(VesperStagePillButton);
        final first = tester.getRect(pills.first);
        final second = tester.getRect(pills.last);
        expect(first.height, greaterThanOrEqualTo(48));
        expect(first.width, greaterThanOrEqualTo(48));
        expect(first.overlaps(second), isFalse);
        await tester.tapAt(first.topCenter + const Offset(0, 2));
        await tester.tapAt(second.topCenter + const Offset(0, 2));
        expect(openedSheets, <VesperPlayerStageSheet>[
          VesperPlayerStageSheet.menu,
          VesperPlayerStageSheet.speed,
          VesperPlayerStageSheet.quality,
        ]);
      }
      await tester.pump(const Duration(milliseconds: 400));
      expect(contentTaps, 0);
    });
  }

  for (final portrait in <bool>[true, false]) {
    testWidgets(
        'consumed content tap uses Stage coordinates, portrait=$portrait',
        (tester) async {
      final taps = <Offset>[];
      await pumpStage(tester,
          controlLayout: portrait
              ? VesperStageControlLayout.compact
              : VesperStageControlLayout.expanded, onContentTap: (position) {
        taps.add(position);
        return true;
      });
      final origin = tester.getTopLeft(find.byType(VesperPlayerStage));
      const localPosition = Offset(145, 100);
      await tester.tapAt(origin + localPosition);
      expect(taps, isEmpty);
      await tester.pump(const Duration(milliseconds: 400));

      expect(taps, <Offset>[localPosition]);
      expect(controlsIgnoreInput(tester), isFalse);
      expect(platform.togglePauseCount, 0);

      // Hiding controls changes the gesture height, but not its coordinates.
      await tester.pump(const Duration(seconds: 3));
      expect(controlsIgnoreInput(tester), isTrue);
      await tester.tapAt(origin + localPosition);
      await tester.pump(const Duration(milliseconds: 400));
      expect(taps, <Offset>[localPosition, localPosition]);
      expect(controlsIgnoreInput(tester), isTrue);
    });
  }

  testWidgets(
      'unconsumed content tap preserves controls and keep-visible rules',
      (tester) async {
    var calls = 0;
    bool handleTap(Offset _) {
      calls += 1;
      return false;
    }

    await pumpStage(tester, onContentTap: handleTap);
    await tester.tapAt(const Offset(400, 300));
    await tester.pump(const Duration(milliseconds: 400));
    expect(calls, 1);
    expect(controlsIgnoreInput(tester), isTrue);

    await pumpStage(tester, onContentTap: handleTap, keepControlsVisible: true);
    await tester.tapAt(const Offset(400, 300));
    await tester.pump(const Duration(milliseconds: 400));
    expect(calls, 2);
    expect(controlsIgnoreInput(tester), isFalse);
  });

  for (final layout in VesperStageControlLayout.values) {
    for (final fullscreen in <bool>[false, true]) {
      testWidgets(
          '$layout fullscreen=$fullscreen uses the actual fullscreen action',
          (tester) async {
        await pumpStage(tester,
            controlLayout: layout,
            isFullscreen: fullscreen,
            stageSize: const Size(390, 560));
        expect(
            find.byIcon(fullscreen
                ? Icons.fullscreen_exit_rounded
                : Icons.fullscreen_rounded),
            findsOneWidget);
        await tapControl(
            tester,
            find.byIcon(fullscreen
                ? Icons.fullscreen_exit_rounded
                : Icons.fullscreen_rounded));
        expect(fullscreenToggleCount, 1);
        expect(tester.takeException(), isNull);
      });
    }
  }

  testWidgets('resizing to portrait cancels stage seek before release',
      (tester) async {
    await pumpStage(tester);
    final drag = await tester.startGesture(const Offset(400, 300));
    await drag.moveBy(const Offset(50, 0));
    await drag.moveBy(const Offset(40, 0));
    await tester.pump();
    await pumpStage(tester,
        stageSize: const Size(390, 560), isFullscreen: true);
    await drag.up();
    await tester.pump(const Duration(milliseconds: 100));
    expect(platform.seekRatios, isEmpty);
    expect(tester.takeException(), isNull);
  });

  testWidgets('fullscreen change cancels timeline seek with the same layout',
      (tester) async {
    await pumpStage(tester);
    final drag = await tester
        .startGesture(tester.getCenter(find.byType(VesperTimelineScrubber)));
    await drag.moveBy(const Offset(20, 0));
    await tester.pump();
    await pumpStage(tester, isFullscreen: true);
    await drag.up();
    await tester.pump(const Duration(milliseconds: 100));
    expect(platform.seekRatios, isEmpty);
  });

  testWidgets('layout change restores a held temporary playback speed',
      (tester) async {
    await pumpStage(tester);
    final hold = await tester.startGesture(const Offset(400, 300));
    await tester.pump(const Duration(milliseconds: 600));
    expect(platform.playbackRates, <double>[2]);
    await pumpStage(tester,
        controlLayout: VesperStageControlLayout.expanded, isFullscreen: true);
    expect(platform.playbackRates, <double>[2, 1]);
    await hold.up();
    await tester.pump();
    expect(platform.playbackRates, <double>[2, 1]);
  });

  testWidgets('double taps, drags, long presses and cancellation skip content',
      (tester) async {
    var calls = 0;
    await pumpStage(tester, onContentTap: (_) {
      calls += 1;
      return true;
    });
    const point = Offset(400, 300);
    await tester.tapAt(point);
    await tester.pump(const Duration(milliseconds: 50));
    await tester.tapAt(point);
    await tester.pump(const Duration(milliseconds: 400));
    expect(platform.togglePauseCount, 1);
    expect(calls, 0);

    await tester.dragFrom(point, const Offset(60, 0));
    await tester.pump(const Duration(milliseconds: 400));
    expect(platform.seekRatios, isNotEmpty);
    await tester.longPressAt(point);
    await tester.pump(const Duration(milliseconds: 400));
    expect(platform.playbackRates, <double>[2, 1]);
    final cancelled = await tester.startGesture(point);
    await cancelled.cancel();
    await tester.pump(const Duration(milliseconds: 400));
    expect(calls, 0);
  });

  testWidgets('controls and their reserved bottom area skip content',
      (tester) async {
    var calls = 0;
    var backCalls = 0;
    await pumpStage(tester,
        onNavigateBack: () => backCalls++,
        onContentTap: (_) {
          calls += 1;
          return true;
        });
    await tapControl(tester, find.byIcon(Icons.arrow_back_rounded));
    await tapControl(tester, find.byIcon(Icons.more_vert_rounded));
    await tapControl(tester, find.byIcon(Icons.pause_rounded));
    await tapControl(tester, find.byIcon(Icons.fullscreen_rounded));
    await tester.drag(find.byType(VesperTimelineScrubber), const Offset(20, 0));
    final stageRect = tester.getRect(find.byType(VesperPlayerStage));
    await tester.tapAt(stageRect.bottomLeft + const Offset(3, -3));
    await tester.pump(const Duration(milliseconds: 400));
    expect(backCalls, 1);
    expect(openedSheets, <VesperPlayerStageSheet>[VesperPlayerStageSheet.menu]);
    expect(platform.togglePauseCount, 1);
    expect(fullscreenToggleCount, 1);
    expect(calls, 0);
  });

  testWidgets('pending tap uses the latest content handler', (tester) async {
    var oldCalls = 0;
    var newCalls = 0;
    await pumpStage(tester, onContentTap: (_) {
      oldCalls += 1;
      return true;
    });
    await tester.tapAt(const Offset(400, 300));
    await tester.pump(const Duration(milliseconds: 50));
    await pumpStage(tester, onContentTap: (_) {
      newCalls += 1;
      return true;
    });
    await tester.pump(const Duration(milliseconds: 400));
    expect(oldCalls, 0);
    expect(newCalls, 1);
  });

  testWidgets(
      'accessibility tap keeps the controls action without a content hit',
      (tester) async {
    final semantics = tester.ensureSemantics();
    try {
      var calls = 0;
      await pumpStage(tester, onContentTap: (_) {
        calls += 1;
        return true;
      });
      final stageGesture = find.byWidgetPredicate(
        (widget) => widget is GestureDetector && widget.onDoubleTap != null,
      );
      final node = tester.getSemantics(stageGesture);
      tester.binding.performSemanticsAction(SemanticsActionEvent(
        viewId: tester.view.viewId,
        nodeId: node.id,
        type: SemanticsAction.tap,
      ));
      await tester.pump();
      expect(calls, 0);
      expect(controlsIgnoreInput(tester), isTrue);
    } finally {
      semantics.dispose();
    }
  });

  for (final enterPip in <bool>[true, false]) {
    testWidgets(
        'pending content tap cancelled on ${enterPip ? 'PiP' : 'dispose'}',
        (tester) async {
      var calls = 0;
      bool handleTap(Offset _) {
        calls += 1;
        return true;
      }

      await pumpStage(tester, onContentTap: handleTap);
      await tester.tapAt(const Offset(400, 300));
      await tester.pump(const Duration(milliseconds: 50));
      if (enterPip) {
        await pumpStage(tester,
            onContentTap: handleTap, pictureInPicturePresentation: true);
      } else {
        await tester.pumpWidget(const SizedBox.shrink());
      }
      await tester.pump(const Duration(milliseconds: 400));
      expect(calls, 0);
    });
  }

  testWidgets('top bar action slots render primary left of secondary',
      (tester) async {
    const primaryKey = Key('stage-primary-action');
    const secondaryKey = Key('stage-secondary-action');

    await pumpStage(
      tester,
      topBarPrimaryAction: const SizedBox.square(
        key: primaryKey,
        dimension: 38,
      ),
      topBarSecondaryAction: const SizedBox.square(
        key: secondaryKey,
        dimension: 38,
      ),
    );

    expect(find.byKey(primaryKey), findsOneWidget);
    expect(find.byKey(secondaryKey), findsOneWidget);
    expect(find.byIcon(Icons.more_vert_rounded), findsNothing);
    expect(
      tester.getTopLeft(find.byKey(primaryKey)).dx,
      lessThan(tester.getTopLeft(find.byKey(secondaryKey)).dx),
    );
  });

  testWidgets('default menu action renders when secondary slot is absent',
      (tester) async {
    await pumpStage(tester);

    expect(find.byIcon(Icons.more_vert_rounded), findsOneWidget);
  });

  testWidgets('navigate back action is optional and uses the host label',
      (tester) async {
    var navigateBackCount = 0;
    final semantics = tester.ensureSemantics();
    try {
      await pumpStage(
        tester,
        onNavigateBack: () {
          navigateBackCount += 1;
        },
        navigateBackSemanticLabel: 'Exit listen mode',
      );

      expect(find.byTooltip('Exit listen mode'), findsOneWidget);
      expect(find.bySemanticsLabel('Exit listen mode'), findsOneWidget);
      await tapControl(tester, find.byIcon(Icons.arrow_back_rounded));
      expect(navigateBackCount, 1);

      await pumpStage(tester);
      expect(find.byIcon(Icons.arrow_back_rounded), findsNothing);
    } finally {
      semantics.dispose();
    }
  });

  testWidgets('content overlay cannot intercept stage or control input',
      (tester) async {
    var overlayTapCount = 0;
    final semantics = tester.ensureSemantics();
    try {
      await pumpStage(
        tester,
        contentOverlay: Semantics(
          label: 'Host overlay content',
          child: GestureDetector(
            key: const Key('content-overlay'),
            behavior: HitTestBehavior.opaque,
            onTap: () {
              overlayTapCount += 1;
            },
            child: const SizedBox.expand(),
          ),
        ),
      );

      expect(find.byKey(const Key('content-overlay')), findsOneWidget);
      expect(find.bySemanticsLabel('Host overlay content'), findsNothing);
      await tester.tapAt(const Offset(400, 300));
      await tester.pump(const Duration(milliseconds: 400));
      expect(overlayTapCount, 0);

      await tester.tapAt(const Offset(400, 300));
      await tester.pump(const Duration(milliseconds: 400));
      await tapControl(tester, find.byIcon(Icons.pause_rounded));
      await tester.pump();

      expect(overlayTapCount, 0);
      expect(platform.togglePauseCount, 1);
    } finally {
      semantics.dispose();
    }
  });

  testWidgets('playback rate badge preserves quarter speeds', (tester) async {
    await pumpStage(
      tester,
      controlLayout: VesperStageControlLayout.expanded,
      snapshot: _playingSnapshot.copyWith(playbackRate: 1.25),
    );
    expect(find.text('1.25x'), findsOneWidget);
    expect(speedBadge(0.75), '0.75x');
    expect(speedBadge(1), '1.0x');
  });

  testWidgets('empty landscape slot does not move built-in controls',
      (tester) async {
    await pumpStage(tester, controlLayout: VesperStageControlLayout.expanded);
    final speedWithoutSlot =
        tester.getRect(find.byType(VesperStagePillButton).first);

    await pumpStage(
      tester,
      controlLayout: VesperStageControlLayout.expanded,
      expandedControlBarLeading: const SizedBox.shrink(
        key: Key('empty-landscape-slot'),
      ),
    );
    final speedWithEmptySlot =
        tester.getRect(find.byType(VesperStagePillButton).first);

    expect(speedWithEmptySlot, speedWithoutSlot);
  });

  testWidgets('landscape slot accepts fixed and flexible host widths',
      (tester) async {
    await pumpStage(
      tester,
      controlLayout: VesperStageControlLayout.expanded,
      expandedControlBarLeading: const SizedBox(
        key: Key('fixed-landscape-slot'),
        width: 72,
        height: 38,
      ),
    );

    expect(
      tester.getSize(find.byKey(const Key('fixed-landscape-slot'))).width,
      72,
    );
    expect(
      tester.getTopLeft(find.byKey(const Key('fixed-landscape-slot'))).dx,
      greaterThan(tester.getTopLeft(find.byIcon(Icons.pause_rounded)).dx),
    );

    await pumpStage(
      tester,
      controlLayout: VesperStageControlLayout.expanded,
      expandedControlBarLeading: const Expanded(
        child: SizedBox(
          key: Key('flex-landscape-slot'),
          height: 38,
        ),
      ),
    );

    final flexibleSlot =
        tester.getRect(find.byKey(const Key('flex-landscape-slot')));
    final speedButton =
        tester.getRect(find.byType(VesperStagePillButton).first);
    // The slot and the adjacent Spacer divide the space left by the buttons.
    expect(flexibleSlot.width, greaterThan(0));
    expect(
        speedButton.left - flexibleSlot.right, closeTo(flexibleSlot.width, 1));
  });

  testWidgets('keepControlsVisible restarts auto-hide after release',
      (tester) async {
    bool controlsIgnoreInput() {
      return tester
          .widgetList<IgnorePointer>(
            find.ancestor(
              of: find.byType(VesperStageIconButton).first,
              matching: find.byType(IgnorePointer),
            ),
          )
          .any((widget) => widget.ignoring);
    }

    await pumpStage(tester, keepControlsVisible: true);
    await tester.pump(const Duration(seconds: 4));
    expect(controlsIgnoreInput(), isFalse);

    await pumpStage(tester);
    await tester.pump(const Duration(milliseconds: 2900));
    expect(controlsIgnoreInput(), isFalse);
    await tester.pump(const Duration(milliseconds: 200));
    expect(controlsIgnoreInput(), isTrue);
  });

  testWidgets('stage uses supplied visible strings', (tester) async {
    await pumpStage(
      tester,
      snapshot: _playingSnapshot.copyWith(isBuffering: true),
      strings: const VesperPlayerStageStrings(
        buffering: 'Loading media',
        vodTimelineBadge: 'On-demand asset',
      ),
    );

    expect(find.text('Loading media'), findsOneWidget);
    expect(find.text('On-demand asset'), findsOneWidget);
  });

  testWidgets('stage defaults to English copy for an English locale',
      (tester) async {
    await pumpStage(
      tester,
      locale: const Locale('en'),
      snapshot: _playingSnapshot.copyWith(isBuffering: true),
    );

    expect(find.text('Buffering'), findsOneWidget);
    expect(find.text('Video on demand'), findsOneWidget);
  });

  testWidgets('stage follows a Chinese locale without explicit strings',
      (tester) async {
    final semantics = tester.ensureSemantics();
    try {
      await pumpStage(
        tester,
        locale: const Locale('zh'),
        snapshot: _playingSnapshot.copyWith(isBuffering: true),
      );

      expect(find.text('缓冲中'), findsOneWidget);
      expect(find.text('点播视频'), findsOneWidget);
      expect(find.text('Buffering'), findsNothing);
      expect(find.bySemanticsLabel('播放进度'), findsOneWidget);
    } finally {
      semantics.dispose();
    }
  });

  testWidgets('strings scope overrides the locale default', (tester) async {
    await pumpStage(
      tester,
      locale: const Locale('en'),
      snapshot: _playingSnapshot.copyWith(isBuffering: true),
      wrapStage: (stage) => VesperPlayerStageStringsScope(
        strings: const VesperPlayerStageStrings.zhHans()
            .copyWith(buffering: '加载中'),
        child: stage,
      ),
    );

    expect(find.text('加载中'), findsOneWidget);
    expect(find.text('点播视频'), findsOneWidget);
  });

  testWidgets('explicit stage strings take precedence over the scope',
      (tester) async {
    await pumpStage(
      tester,
      locale: const Locale('zh'),
      snapshot: _playingSnapshot.copyWith(isBuffering: true),
      strings: const VesperPlayerStageStrings(buffering: 'Host buffering'),
      wrapStage: (stage) => VesperPlayerStageStringsScope(
        strings: const VesperPlayerStageStrings.zhHans(),
        child: stage,
      ),
    );

    expect(find.text('Host buffering'), findsOneWidget);
    expect(find.text('缓冲中'), findsNothing);
  });

  test('built-in strings resolve by language and support copyWith', () {
    expect(VesperPlayerStageStrings.forLocale(null),
        const VesperPlayerStageStrings());
    expect(VesperPlayerStageStrings.forLocale(const Locale('fr')),
        const VesperPlayerStageStrings.en());
    expect(
        VesperPlayerStageStrings.forLocale(
            const Locale.fromSubtags(languageCode: 'zh', scriptCode: 'Hant')),
        const VesperPlayerStageStrings.zhHans());
    expect(VesperPlayerStageStrings.forLocale(const Locale('zh', 'CN')).play,
        '播放');

    final custom =
        const VesperPlayerStageStrings.zhHans().copyWith(play: '开始');
    expect(custom.play, '开始');
    expect(custom.pause, '暂停');
    expect(custom, isNot(const VesperPlayerStageStrings.zhHans()));
    expect(custom.hashCode,
        const VesperPlayerStageStrings.zhHans().copyWith(play: '开始').hashCode);
  });

  testWidgets('standalone primary button follows the strings scope',
      (tester) async {
    final semantics = tester.ensureSemantics();
    try {
      await tester.pumpWidget(MaterialApp(
        home: VesperPlayerStageStringsScope(
          strings: const VesperPlayerStageStrings.zhHans(),
          child: Center(
              child: VesperStagePrimaryPlayButton(
                  isPlaying: true, onPressed: () {})),
        ),
      ));
      expect(find.bySemanticsLabel('暂停'), findsOneWidget);
    } finally {
      semantics.dispose();
    }
  });

  for (final layout in VesperStageControlLayout.values) {
    testWidgets('skin overrides and builder fallback preserve actions: $layout',
        (tester) async {
      final semantics = tester.ensureSemantics();
      try {
        final skin = VesperPlayerStageSkin(
          icons: const VesperPlayerStageIcons(
              pause: Icons.stop, fullscreen: Icons.open_in_full),
          colors: const VesperStageColors(foreground: Colors.cyan),
          iconBuilder: (context, role, style) =>
              role == VesperStageIconRole.navigateBack
                  ? Semantics(
                      label: 'Decorative child',
                      child: SizedBox.square(
                          key: const Key('custom-back'), dimension: style.size))
                  : null,
        );
        var backCount = 0;
        await pumpStage(tester,
            skin: skin,
            controlLayout: layout,
            onNavigateBack: () => backCount++);
        expect(find.byKey(const Key('custom-back')), findsOneWidget);
        expect(find.bySemanticsLabel('Decorative child'), findsNothing);
        expect(tester.widget<Icon>(find.byIcon(Icons.stop)).color, Colors.cyan);
        expect(find.byIcon(Icons.more_vert_rounded), findsOneWidget);
        await tester.tap(find.bySemanticsLabel('Back'));
        await tester.tap(find.bySemanticsLabel('Pause'));
        await tester.tap(find.bySemanticsLabel('Fullscreen'));
        expect(backCount, 1);
        expect(platform.togglePauseCount, 1);
        expect(fullscreenToggleCount, 1);
        expect(tester.takeException(), isNull);
      } finally {
        semantics.dispose();
      }
    });
  }

  testWidgets(
      'skin changes retain the player view and update state-specific icons',
      (tester) async {
    await pumpStage(tester);
    final viewState = tester.state(find.byType(VesperPlayerView));
    final viewportUpdates = platform.viewportUpdateCount;
    final skin = VesperPlayerStageSkin(
        iconBuilder: (context, role, style) => SizedBox.square(
            key: ValueKey('skin-${role.name}'), dimension: style.size));
    await pumpStage(tester, skin: skin);
    expect(find.byKey(const ValueKey('skin-pause')), findsOneWidget);
    expect(find.byKey(const ValueKey('skin-fullscreen')), findsOneWidget);
    expect(tester.state(find.byType(VesperPlayerView)), same(viewState));
    expect(platform.viewportUpdateCount, viewportUpdates);
    expect(platform.togglePauseCount, 0);
    expect(platform.seekRatios, isEmpty);
    await pumpStage(tester,
        skin: skin,
        isFullscreen: true,
        snapshot: _playingSnapshot.copyWith(
            playbackState: VesperPlaybackState.paused));
    expect(find.byKey(const ValueKey('skin-play')), findsOneWidget);
    expect(find.byKey(const ValueKey('skin-exitFullscreen')), findsOneWidget);
    await pumpStage(tester);
    expect(find.byIcon(Icons.pause_rounded), findsOneWidget);
    expect(find.byKey(const ValueKey('skin-pause')), findsNothing);
    expect(tester.state(find.byType(VesperPlayerView)), same(viewState));
  });

  testWidgets('HUD uses all three skin roles', (tester) async {
    final seen = <VesperStageIconRole>{};
    final skin = VesperPlayerStageSkin(iconBuilder: (context, role, style) {
      seen.add(role);
      return SizedBox.square(dimension: style.size);
    });
    await pumpStage(tester, skin: skin);
    await tester.dragFrom(const Offset(230, 310), const Offset(0, -40));
    await tester.pump();
    expect(seen, contains(VesperStageIconRole.brightness));
    await tester.dragFrom(const Offset(550, 310), const Offset(0, -40));
    await tester.pump();
    expect(seen, contains(VesperStageIconRole.volume));
    await tester.longPressAt(const Offset(400, 300));
    await tester.pump();
    expect(seen, contains(VesperStageIconRole.speed));
  });

  testWidgets('host buttons inherit skin and preserve the minimum hit target',
      (tester) async {
    const skin = VesperPlayerStageSkin(
      colors: VesperStageColors(
          foreground: Colors.green, buttonBackground: Colors.blue),
      metrics: VesperStageMetrics(
          toolbar:
              VesperStageButtonStyle(size: 20, iconSize: 12, borderRadius: 4)),
    );
    var hostTaps = 0;
    await pumpStage(tester,
        skin: skin,
        topBarPrimaryAction: VesperStageIconButton(
          key: const Key('host-button'),
          icon: const Icon(Icons.favorite),
          label: 'Favorite',
          variant: VesperStageButtonVariant.toolbar,
          onPressed: () => hostTaps++,
        ));
    final button = find.byKey(const Key('host-button'));
    expect(tester.getSize(button), const Size(48, 48));
    final iconContext = tester.element(find.byIcon(Icons.favorite));
    expect(IconTheme.of(iconContext).color, Colors.green);
    expect(IconTheme.of(iconContext).size, 12);
    await tester.tapAt(tester.getRect(button).centerLeft + const Offset(2, 0));
    expect(hostTaps, 1);
  });

  testWidgets('standalone icons inherit skin defaults and explicit overrides',
      (tester) async {
    final received = <VesperStageIconRole, VesperStageIconStyle>{};
    await tester.pumpWidget(MaterialApp(
      home: IconTheme(
        data: const IconThemeData(size: 32, color: Colors.red),
        child: VesperPlayerStageTheme(
          skin: VesperPlayerStageSkin(
            colors: const VesperStageColors(foreground: Colors.green),
            metrics: const VesperStageMetrics(
                standard: VesperStageButtonStyle(iconSize: 12)),
            iconBuilder: (context, role, style) {
              received[role] = style;
              return null;
            },
          ),
          child: const Row(children: [
            VesperStageIcon(VesperStageIconRole.play),
            VesperStageIcon(VesperStageIconRole.pause,
                size: 18, color: Colors.blue),
          ]),
        ),
      ),
    ));
    expect(received[VesperStageIconRole.play]!.size, 12);
    expect(received[VesperStageIconRole.play]!.color, Colors.green);
    expect(received[VesperStageIconRole.pause]!.size, 18);
    expect(received[VesperStageIconRole.pause]!.color, Colors.blue);
  });

  testWidgets('standalone primary button uses the same icon and label contract',
      (tester) async {
    var taps = 0;
    final semantics = tester.ensureSemantics();
    try {
      await tester.pumpWidget(MaterialApp(
          home: VesperPlayerStageTheme(
        skin: const VesperPlayerStageSkin(
            icons: VesperPlayerStageIcons(play: Icons.start)),
        child: Center(
            child: VesperStagePrimaryPlayButton(
                isPlaying: false,
                strings: const VesperPlayerStageStrings(play: 'Start playback'),
                onPressed: () => taps++)),
      )));
      expect(find.byIcon(Icons.start), findsOneWidget);
      await tester.tap(find.bySemanticsLabel('Start playback'));
      expect(taps, 1);
    } finally {
      semantics.dispose();
    }
  });

  testWidgets('snapshot-only updates keep the player view stable',
      (tester) async {
    await pumpStage(tester);
    final viewportUpdatesAfterInitialLayout = platform.viewportUpdateCount;

    await pumpStage(
      tester,
      snapshot: _playingSnapshot.copyWith(
        timeline: const VesperTimeline(
          kind: VesperTimelineKind.vod,
          isSeekable: true,
          seekableRange: null,
          liveEdgeMs: null,
          positionMs: 60000,
          durationMs: 100000,
        ),
      ),
    );

    expect(
      platform.viewportUpdateCount,
      viewportUpdatesAfterInitialLayout,
    );
  });

  testWidgets('empty left-side vertical drags drive brightness controls',
      (tester) async {
    await pumpStage(tester);

    await tester.dragFrom(const Offset(280, 300), const Offset(0, -80));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 400));

    expect(deviceControls.brightnessSets, isNotEmpty);
    expect(deviceControls.brightnessSets.last, greaterThan(0.5));
  });

  testWidgets('brightness at 100 percent does not block the next stage drag',
      (tester) async {
    deviceControls.setBrightnessResult = 1.0;
    await pumpStage(tester);

    await tester.dragFrom(const Offset(280, 300), const Offset(0, -120));
    await tester.pump();
    final firstSetCount = deviceControls.brightnessSets.length;

    await tester.dragFrom(const Offset(280, 300), const Offset(0, -40));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 400));

    expect(firstSetCount, greaterThan(0));
    expect(deviceControls.brightnessSets.length, greaterThan(firstSetCount));
  });

  testWidgets(
      'timeline accessibility actions announce and commit bounded seeks',
      (tester) async {
    final semantics = tester.ensureSemantics();
    try {
      Future<SemanticsNode> timelineAt(int seconds,
          {bool seekable = true}) async {
        await pumpStage(tester,
            snapshot: _playingSnapshot.copyWith(
              timeline: VesperTimeline(
                kind: VesperTimelineKind.vod,
                isSeekable: seekable,
                seekableRange: null,
                liveEdgeMs: null,
                positionMs: seconds * 1000,
                durationMs: 100000,
              ),
            ));
        return find.semantics.byLabel('Playback position').evaluate().single;
      }

      final middle = await timelineAt(45);
      expect(middle.value, '45%');
      expect(middle.increasedValue, '50%');
      expect(middle.decreasedValue, '40%');
      middle.owner!.performAction(middle.id, SemanticsAction.increase);
      middle.owner!.performAction(middle.id, SemanticsAction.decrease);
      final nearEnd = await timelineAt(98);
      expect(nearEnd.increasedValue, '100%');
      nearEnd.owner!.performAction(nearEnd.id, SemanticsAction.increase);
      final nearStart = await timelineAt(2);
      expect(nearStart.decreasedValue, '0%');
      nearStart.owner!.performAction(nearStart.id, SemanticsAction.decrease);
      expect(platform.seekRatios, [0.5, 0.4, 1.0, 0.0]);

      final disabled =
          (await timelineAt(45, seekable: false)).getSemanticsData();
      expect(disabled.hasAction(SemanticsAction.increase), isFalse);
      expect(disabled.hasAction(SemanticsAction.decrease), isFalse);
    } finally {
      semantics.dispose();
    }
  });

  testWidgets('visible timeline and buttons remain clickable', (tester) async {
    await pumpStage(tester);

    await tapControl(tester, find.byIcon(Icons.pause_rounded).first);
    await tester.pump();
    expect(platform.togglePauseCount, 1);

    await tester.tap(find.byType(VesperTimelineScrubber));
    await tester.pump();
    expect(platform.seekRatios, isNotEmpty);

    await tapControl(tester, find.byIcon(Icons.fullscreen_rounded));
    await tester.pump();
    expect(fullscreenToggleCount, 1);
  });

  testWidgets(
      'windowed timeline drag keeps the scrubber gesture and uses its bounds',
      (tester) async {
    await pumpStage(tester);

    final scrubberRect = tester.getRect(find.byType(VesperTimelineScrubber));
    final start = Offset(
      scrubberRect.left + scrubberRect.width * 0.15,
      scrubberRect.center.dy,
    );
    final end = Offset(
      scrubberRect.left + scrubberRect.width * 0.85,
      scrubberRect.center.dy,
    );

    final gesture = await tester.startGesture(start);
    await gesture.moveTo(
      end,
      timeStamp: const Duration(milliseconds: 240),
    );
    await gesture.up();
    await tester.pump();

    expect(platform.seekRatios, isNotEmpty);
    expect(platform.seekRatios, hasLength(1));
    expect(platform.seekRatios.last, closeTo(0.85, 0.08));
  });

  testWidgets(
      'windowed timeline drag is not claimed by the portrait scroll view',
      (tester) async {
    final scrollController = ScrollController();
    addTearDown(scrollController.dispose);
    await pumpStage(
      tester,
      insideVerticalScrollView: true,
      scrollController: scrollController,
    );

    final scrubberRect = tester.getRect(find.byType(VesperTimelineScrubber));
    final gesture = await tester.startGesture(
      Offset(scrubberRect.left + scrubberRect.width * 0.12,
          scrubberRect.center.dy),
    );
    await gesture.moveBy(
      const Offset(8, -24),
      timeStamp: const Duration(milliseconds: 40),
    );
    for (final step in <double>[0.26, 0.43, 0.61, 0.79, 0.88]) {
      await gesture.moveTo(
        Offset(
          scrubberRect.left + scrubberRect.width * step,
          scrubberRect.center.dy + (step < 0.6 ? 3 : -3),
        ),
        timeStamp: Duration(milliseconds: (step * 600).round()),
      );
    }
    await gesture.up();
    await tester.pump();

    expect(scrollController.offset, 0);
    expect(platform.seekRatios, hasLength(1));
    expect(platform.seekRatios.single, closeTo(0.88, 0.08));
  });

  testWidgets('scrubber drag survives sibling width changes', (tester) async {
    final previews = <double>[];
    final commits = <double>[];

    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: Center(
            child: SizedBox(
              width: 360,
              child: StatefulBuilder(
                builder: (context, setState) {
                  final expandedSummary = previews.isNotEmpty;
                  return Row(
                    children: <Widget>[
                      Expanded(
                        child: VesperTimelineScrubber(
                          displayedRatio:
                              previews.isEmpty ? 0.1 : previews.last,
                          compact: true,
                          onSeekPreview: (ratio) {
                            previews.add(ratio);
                            setState(() {});
                          },
                          onSeekCommit: commits.add,
                          onSeekCancel: () {},
                        ),
                      ),
                      Text(expandedSummary ? '00:00/03:13' : '0'),
                    ],
                  );
                },
              ),
            ),
          ),
        ),
      ),
    );

    final scrubber = find.byType(VesperTimelineScrubber);
    final initialRect = tester.getRect(scrubber);
    final gesture = await tester.startGesture(Offset(
      initialRect.left + initialRect.width * 0.1,
      initialRect.center.dy,
    ));
    await gesture.moveTo(
      Offset(
          initialRect.left + initialRect.width * 0.35, initialRect.center.dy),
      timeStamp: const Duration(milliseconds: 80),
    );
    await tester.pump();

    final resizedRect = tester.getRect(scrubber);
    expect(resizedRect.width, lessThan(initialRect.width));
    await gesture.moveTo(
      Offset(resizedRect.left + resizedRect.width * 0.8, resizedRect.center.dy),
      timeStamp: const Duration(milliseconds: 160),
    );
    await gesture.up();
    await tester.pump();

    expect(previews, isNotEmpty);
    expect(previews.last, closeTo(0.8, 0.08));
    expect(commits, hasLength(1));
    expect(commits.single, closeTo(0.8, 0.08));
  });

  testWidgets(
      'scrubber commits the pointer-up position when the final move is coalesced',
      (tester) async {
    final previews = <double>[];
    final commits = <double>[];

    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: Center(
            child: SizedBox(
              width: 360,
              child: VesperTimelineScrubber(
                displayedRatio: 0.1,
                compact: true,
                onSeekPreview: previews.add,
                onSeekCommit: commits.add,
                onSeekCancel: () {},
              ),
            ),
          ),
        ),
      ),
    );
    await tester.pump();

    final scrubberRect = tester.getRect(find.byType(VesperTimelineScrubber));
    final start = Offset(
      scrubberRect.left + scrubberRect.width * 0.1,
      scrubberRect.center.dy,
    );
    final lastMove = Offset(
      scrubberRect.left + scrubberRect.width * 0.35,
      scrubberRect.center.dy,
    );
    final release = Offset(
      scrubberRect.left + scrubberRect.width * 0.9,
      scrubberRect.center.dy,
    );
    final pointer = TestPointer(41);

    await tester.sendEventToBinding(pointer.down(start));
    await tester.sendEventToBinding(pointer.move(lastMove));
    await tester.sendEventToBinding(
      PointerUpEvent(pointer: pointer.pointer, position: release),
    );
    await tester.pump();

    expect(previews, isNotEmpty);
    expect(commits, hasLength(1));
    expect(previews.last, closeTo(0.9, 0.04));
    expect(commits.single, closeTo(0.9, 0.04));
  });

  testWidgets(
      'picture in picture presentation hides custom chrome and gestures',
      (tester) async {
    await pumpStage(
      tester,
      contentOverlay: const SizedBox(key: Key('picture-overlay')),
      pictureInPicturePresentation: true,
      snapshot: _playingSnapshot.copyWith(isBuffering: true),
    );

    expect(find.text('Sample'), findsNothing);
    expect(find.text('Loading media'), findsNothing);
    expect(find.byIcon(Icons.more_vert_rounded), findsNothing);
    expect(find.byIcon(Icons.pause_rounded), findsNothing);
    expect(find.byType(VesperTimelineScrubber), findsNothing);
    expect(find.byKey(const Key('picture-overlay')), findsNothing);

    await tester.tapAt(const Offset(400, 300));
    await tester.pump(const Duration(milliseconds: 400));
    await tester.tapAt(const Offset(400, 300));
    await tester.pump();

    expect(platform.togglePauseCount, 0);
    expect(openedSheets, isEmpty);
  });
}

final _playingSnapshot = VesperPlayerSnapshot(
  title: 'Sample',
  subtitle: '',
  sourceLabel: '',
  playbackState: VesperPlaybackState.playing,
  playbackRate: 1,
  isBuffering: false,
  isInterrupted: false,
  hasVideoSurface: true,
  timeline: VesperTimeline(
    kind: VesperTimelineKind.vod,
    isSeekable: true,
    seekableRange: null,
    liveEdgeMs: null,
    positionMs: 50000,
    durationMs: 100000,
  ),
);

final class _FakeDeviceControls implements VesperPlayerDeviceControls {
  final brightnessSets = <double>[];
  double currentBrightness = 0.5;
  double? setBrightnessResult;

  @override
  Future<double?> currentBrightnessRatio() => SynchronousFuture<double?>(
        currentBrightness,
      );

  @override
  Future<double?> setBrightnessRatio(double ratio) {
    brightnessSets.add(ratio);
    return SynchronousFuture<double?>(setBrightnessResult ?? ratio);
  }

  @override
  Future<double?> currentVolumeRatio() => SynchronousFuture<double?>(0.5);

  @override
  Future<double?> setVolumeRatio(double ratio) => SynchronousFuture<double?>(
        ratio,
      );
}

final class _FakeVesperPlayerPlatform extends VesperPlayerPlatform {
  var togglePauseCount = 0;
  var viewportUpdateCount = 0;
  final seekRatios = <double>[];
  final playbackRates = <double>[];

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
  }) async =>
      VesperPlatformCreateResult(
        playerId: 'stage-test-player',
        snapshot: _playingSnapshot,
      );

  @override
  Stream<VesperPlayerEvent> eventsFor(String playerId) {
    return const Stream<VesperPlayerEvent>.empty();
  }

  @override
  Future<void> togglePause(String playerId) async {
    togglePauseCount += 1;
  }

  @override
  Future<void> setPlaybackRate(String playerId, double rate) async {
    playbackRates.add(rate);
  }

  @override
  Future<void> seekToRatio(String playerId, double ratio) async {
    seekRatios.add(ratio);
  }

  @override
  Future<void> updateViewport(
    String playerId,
    VesperPlayerViewport viewport,
  ) async {
    viewportUpdateCount += 1;
  }

  @override
  Future<void> clearViewport(String playerId) async {}

  @override
  Future<void> dispose(String playerId) async {}

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}
