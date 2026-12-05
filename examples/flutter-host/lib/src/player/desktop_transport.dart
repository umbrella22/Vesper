import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';
import 'package:vesper_player/vesper_player.dart';

import '../desktop/desktop_theme.dart';
import '../desktop/desktop_widgets.dart';
import '../shell/example_host_strings.dart';
import 'example_player_helpers.dart';

class DesktopTransport extends StatefulWidget {
  const DesktopTransport({
    super.key,
    required this.player,
    required this.onError,
    this.title,
    this.subtitle,
    this.queueCount = 0,
    this.queueOpen = false,
    this.isFullscreen = false,
    this.canExpandRail = false,
    this.railOpen = false,
    this.onBack,
    this.onOpenFile,
    this.onOpenLink,
    this.onToggleQueue,
    this.onToggleRail,
    this.onToggleFullscreen,
    this.onShowShortcuts,
    this.onWindowDrag,
    this.onWindowZoom,
  });

  final VesperPlayerController player;
  final ValueChanged<Object> onError;
  final String? title;
  final String? subtitle;
  final int queueCount;
  final bool queueOpen;
  final bool isFullscreen;
  final bool canExpandRail;
  final bool railOpen;
  final VoidCallback? onBack;
  final VoidCallback? onOpenFile;
  final VoidCallback? onOpenLink;
  final VoidCallback? onToggleQueue;
  final VoidCallback? onToggleRail;
  final VoidCallback? onToggleFullscreen;
  final VoidCallback? onShowShortcuts;
  final VoidCallback? onWindowDrag;
  final VoidCallback? onWindowZoom;

  @override
  State<DesktopTransport> createState() => _DesktopTransportState();
}

class _DesktopTransportState extends State<DesktopTransport> {
  Timer? _timer;
  bool _visible = true;
  bool _overBar = false;
  bool _overHeader = false;
  bool _menu = false;
  bool _focused = false;
  double? _scrub;

  @override
  void initState() {
    super.initState();
    _wake();
  }

  void _wake() {
    if (!_visible) setState(() => _visible = true);
    _timer?.cancel();
    _timer = Timer(const Duration(seconds: 3), () {
      if (mounted &&
          !_overBar &&
          !_overHeader &&
          !_menu &&
          !_focused &&
          !widget.queueOpen &&
          _scrub == null) {
        setState(() => _visible = false);
      }
    });
  }

  Future<void> _run(Future<void> action) async {
    try {
      await action;
    } catch (error) {
      if (mounted) widget.onError(error);
    }
  }

  void _menuChanged(bool open) {
    _menu = open;
    _wake();
  }

  @override
  void dispose() {
    _timer?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return ColoredBox(
      color: DesktopCinemaColors.stageVoid,
      child: MouseRegion(
        onHover: (_) {
          _focused = false;
          _wake();
        },
        onEnter: (_) => _wake(),
        child: Stack(
          fit: StackFit.expand,
          children: <Widget>[
            VesperPlayerView(controller: widget.player),
            GestureDetector(
              behavior: HitTestBehavior.translucent,
              onTap: _wake,
              onDoubleTap: () {
                if (widget.onToggleFullscreen != null) {
                  widget.onToggleFullscreen!();
                } else {
                  _run(widget.player.togglePause());
                }
              },
            ),
            ValueListenableBuilder<VesperPlayerSnapshot>(
              valueListenable: widget.player.snapshotListenable,
              builder: (_, snap, _) => _hudOverlay(snap),
            ),
          ],
        ),
      ),
    );
  }

  Widget _hudOverlay(VesperPlayerSnapshot snap) {
    final show =
        _visible ||
        widget.queueOpen ||
        snap.playbackState != VesperPlaybackState.playing;
    return IgnorePointer(
      ignoring: !show,
      child: AnimatedOpacity(
        opacity: show ? 1 : 0,
        duration: const Duration(milliseconds: 180),
        curve: Curves.easeOutCubic,
        child: Stack(
          fit: StackFit.expand,
          children: <Widget>[
            // Top gradient scrim + floating stage header
            Align(
              alignment: Alignment.topCenter,
              child: Container(
                height: 92,
                decoration: const BoxDecoration(
                  gradient: LinearGradient(
                    begin: Alignment.topCenter,
                    end: Alignment.bottomCenter,
                    colors: <Color>[Color(0xCC090A09), Color(0x00090A09)],
                  ),
                ),
                child: _topHeader(snap),
              ),
            ),
            // Bottom gradient scrim + floating transport capsule
            Align(
              alignment: Alignment.bottomCenter,
              child: Container(
                padding: const EdgeInsets.fromLTRB(24, 34, 24, 22),
                decoration: const BoxDecoration(
                  gradient: LinearGradient(
                    begin: Alignment.bottomCenter,
                    end: Alignment.topCenter,
                    colors: <Color>[Color(0xDC090A09), Color(0x00090A09)],
                  ),
                ),
                child: Center(
                  heightFactor: 1,
                  child: ConstrainedBox(
                    constraints: const BoxConstraints(maxWidth: 780),
                    child: _capsule(snap),
                  ),
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }

  Widget _topHeader(VesperPlayerSnapshot snap) {
    final strings = ExampleHostStrings.of(context);
    final hasHeaderControls =
        widget.onBack != null ||
        widget.onOpenFile != null ||
        widget.onOpenLink != null ||
        widget.onToggleQueue != null;
    if (!hasHeaderControls && (widget.title == null || widget.title!.isEmpty)) {
      return const SizedBox.shrink();
    }

    final trafficLightInset = !widget.isFullscreen && !widget.railOpen
        ? 80.0
        : 20.0;
    final videoSize = snap.videoPresentation;
    final metaParts = <String>[
      if (snap.timeline.kind == VesperTimelineKind.live ||
          snap.timeline.kind == VesperTimelineKind.liveDvr)
        'LIVE',
      if (videoSize != null &&
          videoSize.displayWidth > 0 &&
          videoSize.displayHeight > 0)
        '${videoSize.displayWidth.round()}×${videoSize.displayHeight.round()}',
      if (snap.hdrOutputState == VesperHdrOutputState.hdr) 'HDR',
    ];
    final metaText = widget.subtitle?.isNotEmpty == true
        ? widget.subtitle!
        : metaParts.join(' · ');

    return MouseRegion(
      onEnter: (_) {
        _overHeader = true;
        _wake();
      },
      onExit: (_) {
        _overHeader = false;
        _wake();
      },
      child: GestureDetector(
        behavior: HitTestBehavior.translucent,
        onPanStart: widget.onWindowDrag == null
            ? null
            : (_) => widget.onWindowDrag!(),
        onDoubleTap: widget.onWindowZoom,
        child: Padding(
          padding: EdgeInsets.fromLTRB(trafficLightInset, 14, 20, 0),
          child: SizedBox(
            height: 38,
            child: Row(
              children: <Widget>[
                if (widget.canExpandRail &&
                    widget.onToggleRail != null) ...<Widget>[
                  DesktopGlassIconButton(
                    icon: Icons.view_sidebar_outlined,
                    tooltip: strings[ExampleHostText.desktopSidebar],
                    active: widget.railOpen,
                    onPressed: widget.onToggleRail,
                  ),
                  const SizedBox(width: 4),
                ],
                if (widget.onBack != null) ...<Widget>[
                  DesktopGlassIconButton(
                    icon: Icons.arrow_back_rounded,
                    tooltip: strings[ExampleHostText.desktopStopAndHome],
                    onPressed: widget.onBack,
                  ),
                  const SizedBox(width: 8),
                ],
                const VesperBrandMark(size: 18),
                const SizedBox(width: 10),
                Flexible(
                  child: Text(
                    widget.title?.isNotEmpty == true
                        ? widget.title!
                        : (snap.title.isNotEmpty
                              ? snap.title
                              : (snap.sourceLabel.isNotEmpty
                                    ? snap.sourceLabel
                                    : 'Vesper')),
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: const TextStyle(
                      fontSize: 14,
                      fontWeight: FontWeight.w600,
                      color: DesktopCinemaColors.textPrimary,
                    ),
                  ),
                ),
                if (metaText.isNotEmpty) ...<Widget>[
                  const SizedBox(width: 10),
                  Container(
                    padding: const EdgeInsets.symmetric(
                      horizontal: 7,
                      vertical: 2,
                    ),
                    decoration: BoxDecoration(
                      color: DesktopCinemaColors.textPrimary.withValues(
                        alpha: 0.06,
                      ),
                      borderRadius: BorderRadius.circular(6),
                      border: Border.all(
                        color: DesktopCinemaColors.borderHairline,
                      ),
                    ),
                    child: Text(
                      metaText,
                      style: const TextStyle(
                        fontSize: 11,
                        color: DesktopCinemaColors.textSecondary,
                        fontFeatures: <FontFeature>[
                          FontFeature.tabularFigures(),
                        ],
                      ),
                    ),
                  ),
                ],
                const Spacer(),
                if (widget.onOpenFile != null)
                  DesktopGlassIconButton(
                    icon: Icons.folder_open_rounded,
                    tooltip: strings[ExampleHostText.desktopOpenFile],
                    onPressed: widget.onOpenFile,
                  ),
                if (widget.onOpenLink != null) ...<Widget>[
                  const SizedBox(width: 4),
                  DesktopGlassIconButton(
                    icon: Icons.link_rounded,
                    tooltip: strings[ExampleHostText.desktopOpenLink],
                    onPressed: widget.onOpenLink,
                  ),
                ],
                if (widget.onToggleQueue != null) ...<Widget>[
                  const SizedBox(width: 6),
                  _HeaderQueuePill(
                    count: widget.queueCount,
                    active: widget.queueOpen,
                    tooltip: strings[ExampleHostText.upNext],
                    onPressed: widget.onToggleQueue!,
                  ),
                ],
                if (widget.onShowShortcuts != null) ...<Widget>[
                  const SizedBox(width: 4),
                  DesktopGlassIconButton(
                    icon: Icons.keyboard_rounded,
                    tooltip: strings[ExampleHostText.desktopShortcuts],
                    onPressed: widget.onShowShortcuts,
                  ),
                ],
              ],
            ),
          ),
        ),
      ),
    );
  }

  Widget _capsule(VesperPlayerSnapshot snap) {
    final duration = snap.timeline.durationMs;
    final position = _scrub != null && duration != null
        ? (_scrub! * duration).round()
        : snap.timeline.positionMs;

    return Focus(
      canRequestFocus: false,
      onFocusChange: (focused) {
        _focused =
            focused &&
            FocusManager.instance.highlightMode ==
                FocusHighlightMode.traditional;
        _wake();
      },
      child: MouseRegion(
        onEnter: (_) {
          _overBar = true;
          _wake();
        },
        onExit: (_) {
          _overBar = false;
          _focused = false;
          _wake();
        },
        child: Container(
          decoration: BoxDecoration(
            color: DesktopCinemaColors.surfaceHud,
            borderRadius: BorderRadius.circular(16),
            border: Border.all(color: DesktopCinemaColors.borderHud),
            boxShadow: DesktopCinemaColors.hudShadows,
          ),
          padding: const EdgeInsets.fromLTRB(18, 10, 14, 10),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: <Widget>[
              _DesktopCinemaScrubber(
                enabled: snap.timeline.isSeekable,
                displayedRatio: _scrub ?? snap.timeline.displayedRatio ?? 0,
                durationMs: duration,
                onSeekPreview: (v) {
                  _wake();
                  setState(() => _scrub = v);
                },
                onSeekCommit: (v) {
                  setState(() => _scrub = null);
                  _wake();
                  _run(widget.player.seekToRatio(v));
                },
                onSeekCancel: () {
                  setState(() => _scrub = null);
                  _wake();
                },
              ),
              const SizedBox(height: 6),
              _controlRow(snap, position, duration),
            ],
          ),
        ),
      ),
    );
  }

  Widget _controlRow(
    VesperPlayerSnapshot snap,
    int positionMs,
    int? durationMs,
  ) {
    final strings = ExampleHostStrings.of(context);
    final isPlaying = snap.playbackState == VesperPlaybackState.playing;
    final timecodes = Row(
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        Text(
          formatMillis(positionMs),
          style: const TextStyle(
            fontSize: 12,
            fontWeight: FontWeight.w500,
            color: DesktopCinemaColors.textPrimary,
            fontFeatures: <FontFeature>[FontFeature.tabularFigures()],
          ),
        ),
        const Padding(
          padding: EdgeInsets.symmetric(horizontal: 5),
          child: Text(
            '/',
            style: TextStyle(
              fontSize: 12,
              color: DesktopCinemaColors.textMuted,
            ),
          ),
        ),
        Text(
          durationMs == null ? '–:––' : formatMillis(durationMs),
          style: const TextStyle(
            fontSize: 12,
            color: DesktopCinemaColors.textSecondary,
            fontFeatures: <FontFeature>[FontFeature.tabularFigures()],
          ),
        ),
      ],
    );

    final playButton = _AmberPlayButton(
      isPlaying: isPlaying,
      onPressed: () => _run(widget.player.togglePause()),
    );

    final centerControls = Row(
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        DesktopGlassIconButton(
          icon: Icons.replay_10_rounded,
          iconSize: 20,
          tooltip: strings[ExampleHostText.desktopBackSeconds],
          onPressed: () => _run(widget.player.seekBy(-10000)),
        ),
        const SizedBox(width: 8),
        playButton,
        const SizedBox(width: 8),
        DesktopGlassIconButton(
          icon: Icons.forward_10_rounded,
          iconSize: 20,
          tooltip: strings[ExampleHostText.desktopForwardSeconds],
          onPressed: () => _run(widget.player.seekBy(10000)),
        ),
      ],
    );

    final rightControls = Row(
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        if (snap.capabilities.supportsSessionVolume) _volumeMenu(snap, strings),
        _rateMenu(snap, strings),
        const SizedBox(width: 2),
        _trackMenu(snap, strings, subtitles: false),
        _trackMenu(snap, strings, subtitles: true),
        if (widget.onToggleFullscreen != null) ...<Widget>[
          const SizedBox(width: 2),
          DesktopGlassIconButton(
            icon: widget.isFullscreen
                ? Icons.fullscreen_exit_rounded
                : Icons.fullscreen_rounded,
            iconSize: 20,
            tooltip:
                strings[widget.isFullscreen
                    ? ExampleHostText.desktopExitFullscreen
                    : ExampleHostText.desktopFullscreen],
            onPressed: widget.onToggleFullscreen,
          ),
        ],
      ],
    );

    return LayoutBuilder(
      builder: (_, constraints) {
        if (constraints.maxWidth < 580) {
          return Row(
            mainAxisAlignment: MainAxisAlignment.spaceBetween,
            children: <Widget>[
              Flexible(
                child: FittedBox(fit: BoxFit.scaleDown, child: timecodes),
              ),
              playButton,
              rightControls,
            ],
          );
        }
        return SizedBox(
          height: 44,
          child: Stack(
            alignment: Alignment.center,
            children: <Widget>[
              Align(alignment: Alignment.centerLeft, child: timecodes),
              Center(child: centerControls),
              Align(alignment: Alignment.centerRight, child: rightControls),
            ],
          ),
        );
      },
    );
  }

  Widget _volumeMenu(VesperPlayerSnapshot snap, ExampleHostStrings strings) {
    final label = strings[ExampleHostText.desktopVolume];
    return MenuAnchor(
      onOpen: () => _menuChanged(true),
      onClose: () => _menuChanged(false),
      builder: (_, menu, _) => IconButton(
        visualDensity: VisualDensity.compact,
        tooltip: label,
        iconSize: 18,
        icon: Icon(
          snap.muted || snap.volume == 0
              ? Icons.volume_off_rounded
              : Icons.volume_up_rounded,
        ),
        onPressed: () => menu.isOpen ? menu.close() : menu.open(),
      ),
      menuChildren: [
        SizedBox(
          width: 220,
          child: ValueListenableBuilder<VesperPlayerSnapshot>(
            valueListenable: widget.player.snapshotListenable,
            builder: (_, current, _) {
              final percent = (current.volume * 100).round();
              return Row(
                children: [
                  IconButton(
                    tooltip:
                        strings[current.muted
                            ? ExampleHostText.desktopUnmute
                            : ExampleHostText.desktopMute],
                    icon: Icon(
                      current.muted
                          ? Icons.volume_off_rounded
                          : Icons.volume_up_rounded,
                    ),
                    onPressed: () =>
                        _run(widget.player.setMuted(!current.muted)),
                  ),
                  Expanded(
                    child: Semantics(
                      label: label,
                      child: Slider(
                        value: current.volume,
                        divisions: 100,
                        semanticFormatterCallback: (v) =>
                            '${(v * 100).round()}%',
                        onChanged: (v) => _run(widget.player.setVolume(v)),
                      ),
                    ),
                  ),
                  SizedBox(width: 44, child: Text('$percent%')),
                ],
              );
            },
          ),
        ),
      ],
    );
  }

  Widget _rateMenu(VesperPlayerSnapshot snap, ExampleHostStrings strings) {
    final customRate = (snap.playbackRate - 1.0).abs() >= 0.05;
    return PopupMenuButton<double>(
      tooltip: strings[ExampleHostText.sheetSpeedTitle],
      onOpened: () => _menuChanged(true),
      onCanceled: () => _menuChanged(false),
      initialValue: snap.playbackRate,
      offset: const Offset(0, -240),
      onSelected: (v) {
        _menuChanged(false);
        _run(widget.player.setPlaybackRate(v));
      },
      itemBuilder: (_) => <PopupMenuEntry<double>>[
        for (final v in const <double>[0.5, 0.75, 1.0, 1.25, 1.5, 2.0])
          PopupMenuItem<double>(
            value: v,
            height: 34,
            child: _MenuCheckRow(
              label: speedBadge(v),
              selected: (snap.playbackRate - v).abs() < 0.05,
              tabular: true,
            ),
          ),
      ],
      child: Container(
        height: 30,
        padding: const EdgeInsets.symmetric(horizontal: 10),
        decoration: BoxDecoration(
          color: customRate
              ? DesktopCinemaColors.amber.withValues(alpha: 0.16)
              : DesktopCinemaColors.textPrimary.withValues(alpha: 0.06),
          borderRadius: BorderRadius.circular(8),
          border: Border.all(
            color: customRate
                ? DesktopCinemaColors.amber.withValues(alpha: 0.40)
                : Colors.transparent,
          ),
        ),
        alignment: Alignment.center,
        child: Text(
          speedBadge(snap.playbackRate),
          style: TextStyle(
            fontSize: 12,
            fontWeight: FontWeight.w600,
            color: customRate
                ? DesktopCinemaColors.amber
                : DesktopCinemaColors.textPrimary,
            fontFeatures: const <FontFeature>[FontFeature.tabularFigures()],
          ),
        ),
      ),
    );
  }

  Widget _trackMenu(
    VesperPlayerSnapshot snap,
    ExampleHostStrings strings, {
    required bool subtitles,
  }) {
    final tracks = subtitles
        ? snap.trackCatalog.subtitleTracks
        : snap.trackCatalog.audioTracks;
    final selected = subtitles
        ? snap.trackSelection.subtitle
        : snap.trackSelection.audio;
    final selectedId =
        selected.trackId ??
        (selected.mode == VesperTrackSelectionMode.disabled ? '' : null);
    final hasActiveSubtitle =
        subtitles &&
        selected.mode != VesperTrackSelectionMode.disabled &&
        selected.trackId != null;

    return PopupMenuButton<String>(
      enabled: tracks.isNotEmpty,
      tooltip:
          strings[subtitles
              ? ExampleHostText.sheetSubtitleTitle
              : ExampleHostText.sheetAudioTitle],
      onOpened: () => _menuChanged(true),
      onCanceled: () => _menuChanged(false),
      initialValue: selectedId,
      offset: const Offset(0, -180),
      onSelected: (id) {
        _menuChanged(false);
        final value = id.isEmpty
            ? const VesperTrackSelection.disabled()
            : VesperTrackSelection.track(id);
        _run(
          subtitles
              ? widget.player.setSubtitleTrackSelection(value)
              : widget.player.setAudioTrackSelection(value),
        );
      },
      itemBuilder: (_) => <PopupMenuEntry<String>>[
        if (subtitles)
          PopupMenuItem<String>(
            value: '',
            height: 34,
            child: _MenuCheckRow(
              label: strings[ExampleHostText.sheetSubtitleOff],
              selected: selected.mode == VesperTrackSelectionMode.disabled,
            ),
          ),
        for (final track in tracks)
          PopupMenuItem<String>(
            value: track.id,
            height: 34,
            child: _MenuCheckRow(
              label: track.label ?? track.language ?? track.id,
              selected: selected.trackId == track.id,
            ),
          ),
      ],
      child: SizedBox(
        width: 34,
        height: 34,
        child: Center(
          child: Icon(
            subtitles
                ? Icons.closed_caption_outlined
                : Icons.audiotrack_rounded,
            size: 19,
            color: tracks.isEmpty
                ? DesktopCinemaColors.textMuted
                : hasActiveSubtitle
                ? DesktopCinemaColors.amber
                : DesktopCinemaColors.textSecondary,
          ),
        ),
      ),
    );
  }
}

class _MenuCheckRow extends StatelessWidget {
  const _MenuCheckRow({
    required this.label,
    required this.selected,
    this.tabular = false,
  });

  final String label;
  final bool selected;
  final bool tabular;

  @override
  Widget build(BuildContext context) {
    return Row(
      children: <Widget>[
        Expanded(
          child: Text(
            label,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: TextStyle(
              fontSize: 13,
              fontWeight: selected ? FontWeight.w600 : FontWeight.w400,
              color: selected
                  ? DesktopCinemaColors.amber
                  : DesktopCinemaColors.textPrimary,
              fontFeatures: tabular
                  ? const <FontFeature>[FontFeature.tabularFigures()]
                  : null,
            ),
          ),
        ),
        if (selected) ...<Widget>[
          const SizedBox(width: 10),
          const Icon(
            Icons.check_rounded,
            size: 16,
            color: DesktopCinemaColors.amber,
          ),
        ],
      ],
    );
  }
}

class _HeaderQueuePill extends StatefulWidget {
  const _HeaderQueuePill({
    required this.count,
    required this.active,
    required this.tooltip,
    required this.onPressed,
  });

  final int count;
  final bool active;
  final String tooltip;
  final VoidCallback onPressed;

  @override
  State<_HeaderQueuePill> createState() => _HeaderQueuePillState();
}

class _HeaderQueuePillState extends State<_HeaderQueuePill> {
  bool _hovered = false;

  @override
  Widget build(BuildContext context) {
    return Tooltip(
      message: widget.tooltip,
      child: MouseRegion(
        cursor: SystemMouseCursors.click,
        onEnter: (_) => setState(() => _hovered = true),
        onExit: (_) => setState(() => _hovered = false),
        child: DesktopPressScale(
          child: GestureDetector(
            onTap: widget.onPressed,
            child: AnimatedContainer(
              duration: const Duration(milliseconds: 120),
              height: 30,
              padding: const EdgeInsets.symmetric(horizontal: 10),
              decoration: BoxDecoration(
                color: widget.active
                    ? DesktopCinemaColors.amber.withValues(alpha: 0.16)
                    : _hovered
                    ? DesktopCinemaColors.surfaceHover
                    : DesktopCinemaColors.textPrimary.withValues(alpha: 0.06),
                borderRadius: BorderRadius.circular(8),
                border: Border.all(
                  color: widget.active
                      ? DesktopCinemaColors.amber.withValues(alpha: 0.45)
                      : DesktopCinemaColors.borderHairline,
                ),
              ),
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: <Widget>[
                  Icon(
                    Icons.queue_music_rounded,
                    size: 15,
                    color: widget.active
                        ? DesktopCinemaColors.amber
                        : DesktopCinemaColors.textSecondary,
                  ),
                  const SizedBox(width: 6),
                  Text(
                    '${widget.count}',
                    style: TextStyle(
                      fontSize: 11,
                      fontWeight: FontWeight.w600,
                      color: widget.active
                          ? DesktopCinemaColors.amber
                          : DesktopCinemaColors.textPrimary,
                      fontFeatures: const <FontFeature>[
                        FontFeature.tabularFigures(),
                      ],
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class _AmberPlayButton extends StatefulWidget {
  const _AmberPlayButton({required this.isPlaying, required this.onPressed});

  final bool isPlaying;
  final VoidCallback onPressed;

  @override
  State<_AmberPlayButton> createState() => _AmberPlayButtonState();
}

class _AmberPlayButtonState extends State<_AmberPlayButton> {
  bool _hovered = false;

  @override
  Widget build(BuildContext context) {
    return MouseRegion(
      cursor: SystemMouseCursors.click,
      onEnter: (_) => setState(() => _hovered = true),
      onExit: (_) => setState(() => _hovered = false),
      child: DesktopPressScale(
        child: GestureDetector(
          behavior: HitTestBehavior.opaque,
          onTap: widget.onPressed,
          child: AnimatedContainer(
            duration: const Duration(milliseconds: 120),
            width: 42,
            height: 42,
            decoration: BoxDecoration(
              color: _hovered
                  ? DesktopCinemaColors.amberHover
                  : DesktopCinemaColors.amber,
              shape: BoxShape.circle,
              boxShadow: DesktopCinemaColors.popoverShadows,
            ),
            alignment: Alignment.center,
            child: Icon(
              widget.isPlaying ? Icons.pause_rounded : Icons.play_arrow_rounded,
              size: 25,
              color: DesktopCinemaColors.amberInk,
            ),
          ),
        ),
      ),
    );
  }
}

class _DesktopCinemaScrubber extends StatefulWidget {
  const _DesktopCinemaScrubber({
    required this.enabled,
    required this.displayedRatio,
    required this.durationMs,
    required this.onSeekPreview,
    required this.onSeekCommit,
    required this.onSeekCancel,
  });

  final bool enabled;
  final double displayedRatio;
  final int? durationMs;
  final ValueChanged<double> onSeekPreview;
  final ValueChanged<double> onSeekCommit;
  final VoidCallback onSeekCancel;

  @override
  State<_DesktopCinemaScrubber> createState() => _DesktopCinemaScrubberState();
}

class _DesktopCinemaScrubberState extends State<_DesktopCinemaScrubber> {
  final GlobalKey _trackKey = GlobalKey();
  int? _activePointer;
  bool _dragging = false;
  double? _hoverRatio;

  double _ratioForLocalX(double dx, double width) {
    if (width <= 1) return 0;
    return (dx / width).clamp(0.0, 1.0).toDouble();
  }

  double _ratioForGlobal(Offset global) {
    final box = _trackKey.currentContext?.findRenderObject();
    if (box is RenderBox && box.attached && box.hasSize && box.size.width > 0) {
      return _ratioForLocalX(box.globalToLocal(global).dx, box.size.width);
    }
    return 0;
  }

  @override
  Widget build(BuildContext context) {
    final ratio = widget.displayedRatio.clamp(0.0, 1.0);
    final active = _dragging || _hoverRatio != null;
    final trackHeight = active ? 5.0 : 3.0;
    final thumbSize = active ? 12.0 : 9.0;
    final previewRatio = _dragging ? ratio : _hoverRatio;
    final duration = widget.durationMs;
    final previewMs = previewRatio != null && duration != null && duration > 0
        ? (previewRatio * duration).round()
        : null;

    return LayoutBuilder(
      builder: (_, constraints) {
        final width = math.max(1.0, constraints.maxWidth);
        final thumbLeft = (width - thumbSize) * ratio;
        final tooltipLeft = previewRatio == null
            ? 0.0
            : (width * previewRatio - 26)
                  .clamp(0.0, math.max(0.0, width - 52))
                  .toDouble();

        return Semantics(
          slider: true,
          enabled: widget.enabled,
          value: '${(ratio * 100).round()}%',
          child: MouseRegion(
            cursor: widget.enabled
                ? SystemMouseCursors.click
                : SystemMouseCursors.basic,
            onHover: widget.enabled
                ? (event) => setState(
                    () => _hoverRatio = _ratioForLocalX(
                      event.localPosition.dx,
                      width,
                    ),
                  )
                : null,
            onExit: (_) {
              if (_hoverRatio != null) setState(() => _hoverRatio = null);
            },
            child: Listener(
              behavior: HitTestBehavior.opaque,
              onPointerDown: widget.enabled
                  ? (e) {
                      if (_activePointer != null) return;
                      _activePointer = e.pointer;
                      _dragging = true;
                      widget.onSeekPreview(_ratioForGlobal(e.position));
                    }
                  : null,
              onPointerMove: widget.enabled
                  ? (e) {
                      if (e.pointer != _activePointer) return;
                      widget.onSeekPreview(_ratioForGlobal(e.position));
                    }
                  : null,
              onPointerUp: widget.enabled
                  ? (e) {
                      if (e.pointer != _activePointer) return;
                      final target = _ratioForGlobal(e.position);
                      _activePointer = null;
                      _dragging = false;
                      widget.onSeekCommit(target);
                    }
                  : null,
              onPointerCancel: (e) {
                if (e.pointer != _activePointer) return;
                _activePointer = null;
                _dragging = false;
                widget.onSeekCancel();
              },
              child: SizedBox(
                key: _trackKey,
                height: 22,
                width: double.infinity,
                child: Stack(
                  clipBehavior: Clip.none,
                  alignment: Alignment.centerLeft,
                  children: <Widget>[
                    AnimatedContainer(
                      duration: const Duration(milliseconds: 110),
                      width: double.infinity,
                      height: trackHeight,
                      decoration: BoxDecoration(
                        color: DesktopCinemaColors.textPrimary.withValues(
                          alpha: widget.enabled ? 0.16 : 0.08,
                        ),
                        borderRadius: BorderRadius.circular(999),
                      ),
                    ),
                    AnimatedContainer(
                      duration: const Duration(milliseconds: 110),
                      width: width * ratio,
                      height: trackHeight,
                      decoration: BoxDecoration(
                        color: widget.enabled
                            ? DesktopCinemaColors.amber
                            : DesktopCinemaColors.textMuted,
                        borderRadius: BorderRadius.circular(999),
                      ),
                    ),
                    Positioned(
                      left: thumbLeft,
                      child: AnimatedContainer(
                        duration: const Duration(milliseconds: 110),
                        width: thumbSize,
                        height: thumbSize,
                        decoration: BoxDecoration(
                          color: DesktopCinemaColors.amberKnob,
                          shape: BoxShape.circle,
                          border: Border.all(
                            color: const Color(0xFF181917),
                            width: 1.8,
                          ),
                        ),
                      ),
                    ),
                    if (previewMs != null && widget.enabled)
                      Positioned(
                        left: tooltipLeft,
                        top: -28,
                        child: Container(
                          width: 52,
                          height: 22,
                          alignment: Alignment.center,
                          decoration: BoxDecoration(
                            color: DesktopCinemaColors.surfaceTooltip,
                            borderRadius: BorderRadius.circular(6),
                            border: Border.all(
                              color: DesktopCinemaColors.borderStrong,
                            ),
                            boxShadow: DesktopCinemaColors.popoverShadows,
                          ),
                          child: Text(
                            formatMillis(previewMs),
                            style: const TextStyle(
                              fontSize: 11,
                              fontWeight: FontWeight.w500,
                              color: DesktopCinemaColors.textPrimary,
                              fontFeatures: <FontFeature>[
                                FontFeature.tabularFigures(),
                              ],
                            ),
                          ),
                        ),
                      ),
                  ],
                ),
              ),
            ),
          ),
        );
      },
    );
  }
}
