import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:vesper_player/vesper_player.dart';

import '../desktop/desktop_library_view.dart';
import '../desktop/desktop_theme.dart';
import '../desktop/desktop_widgets.dart';
import '../device/example_local_media_picker.dart';
import '../download/desktop_downloads.dart';
import '../shell/desktop_url_dialog.dart';
import '../shell/example_host_navigation.dart';
import '../shell/example_host_shell.dart';
import '../shell/example_host_strings.dart';
import '../shell/example_library_catalog.dart';
import 'desktop_transport.dart';
import 'example_player_helpers.dart';
import 'example_player_models.dart';

const _desktopHost = MethodChannel(
  'io.github.umbrella22.vesper.example.flutter_host/media_picker',
);

class DesktopPlayerPage extends StatefulWidget {
  const DesktopPlayerPage({super.key, this.initialSource});
  final String? initialSource;

  @override
  State<DesktopPlayerPage> createState() => _DesktopPlayerPageState();
}

class _RecentMedia {
  const _RecentMedia(this.uri, this.label, [this.position = 0]);
  final String uri;
  final String label;
  final int position;
  Map<String, Object?> toMap() => <String, Object?>{
    'uri': uri,
    'label': label,
    'position': position,
  };
}

class _DesktopPlayerPageState extends State<DesktopPlayerPage> {
  final FocusNode _focus = FocusNode();
  ExampleHostNavigationState _nav = const ExampleHostNavigationState();
  final List<_RecentMedia> _recent = <_RecentMedia>[];
  final List<_RecentMedia> _queue = <_RecentMedia>[];
  VesperPlayerController? _player;
  String? _active;
  _RecentMedia? _opening;
  int _request = 0;
  bool _railOpen = true;
  bool _queueOpen = false;
  bool _finished = false;
  bool _isFullscreen = false;
  bool _draggingFiles = false;
  int _savedSecond = -1;
  Future<void>? _historyReady;
  Future<VesperDownloadManager>? _downloads;

  @override
  void initState() {
    super.initState();
    _desktopHost.setMethodCallHandler((call) async {
      switch (call.method) {
        case 'openFiles':
          final files = (call.arguments as List<Object?>)
              .whereType<String>()
              .map(_entry)
              .toList();
          if (files.isNotEmpty && mounted) {
            for (final item in files) {
              _enqueue(item);
            }
            await _open(files.first);
          }
        case 'dragStateChanged':
          if (mounted) {
            setState(() => _draggingFiles = call.arguments == true);
          }
        case 'fullscreenChanged':
          if (mounted) {
            setState(() => _isFullscreen = call.arguments == true);
          }
        default:
          throw MissingPluginException();
      }
    });
    _historyReady = _readHistory();
    final source = widget.initialSource;
    if (source != null) unawaited(_open(_entry(source)));
  }

  _RecentMedia _entry(String value, [String? label]) {
    final uri = value.startsWith('/') ? Uri.file(value) : Uri.parse(value);
    return _RecentMedia(
      uri.toString(),
      label ??
          (uri.pathSegments.lastOrNull?.isNotEmpty == true
              ? uri.pathSegments.last
              : uri.host),
    );
  }

  Future<void> _readHistory() async {
    try {
      final rows = await _desktopHost.invokeListMethod<Object?>('readRecent');
      if (!mounted) return;
      setState(() {
        for (final row in rows ?? const <Object?>[]) {
          if (row case {
            'uri': String uri,
            'label': String label,
            'position': int pos,
          }) {
            _recent.add(_RecentMedia(uri, label, pos));
          }
        }
      });
    } on MissingPluginException {
      // Widget test environment without macOS channel handler.
    } on PlatformException catch (e) {
      _error(e);
    }
  }

  void _saveHistory() {
    unawaited(
      _desktopHost
          .invokeMethod<void>('saveRecent', <Map<String, Object?>>[
            for (final e in _recent) e.toMap(),
          ])
          .catchError((Object e) {
            if (e is! MissingPluginException) _error(e);
          }),
    );
  }

  void _invokeWindow(String method) {
    unawaited(
      _desktopHost.invokeMethod<void>(method).catchError((Object _) {}),
    );
  }

  void _position({bool force = false}) {
    final snap = _player?.snapshot;
    if (snap == null ||
        _active == null ||
        _opening != null ||
        _recent.isEmpty ||
        _recent.first.uri != _active) {
      return;
    }
    final done = snap.playbackState == VesperPlaybackState.finished;
    final pos = done ? 0 : snap.timeline.positionMs;
    if ((force || done || (pos ~/ 1000 - _savedSecond).abs() >= 5) &&
        _recent.first.position != pos) {
      _savedSecond = pos ~/ 1000;
      _recent[0] = _RecentMedia(_active!, _recent.first.label, pos);
      _saveHistory();
    }
    if (done && !_finished) {
      _finished = true;
      final index = _queue.indexWhere((e) => e.uri == _active);
      if (index >= 0 && index + 1 < _queue.length) {
        final next = _queue[index + 1];
        scheduleMicrotask(() {
          if (mounted && _finished && _opening == null) unawaited(_open(next));
        });
      }
    } else if (!done) {
      _finished = false;
    }
  }

  void _enqueue(_RecentMedia item) {
    if (!_queue.any((e) => e.uri == item.uri)) _queue.add(item);
  }

  Future<void> _open(_RecentMedia item, {bool resume = false}) async {
    final request = ++_request;
    _position(force: true);
    setState(() {
      _nav = _nav.selectTab(ExampleHostTab.play);
      _opening = item;
    });
    try {
      await _historyReady;
      if (!mounted || request != _request) return;
      var player = _player;
      if (player == null) {
        player = await VesperPlayerController.create();
        if (!mounted || request != _request) {
          await player.dispose();
          return;
        }
        player.snapshotListenable.addListener(_position);
        setState(() => _player = player);
      }
      final uri = Uri.parse(item.uri);
      final source = uri.scheme == 'http' || uri.scheme == 'https'
          ? VesperPlayerSource.remote(
              uri: item.uri,
              label: item.label,
              protocol: inferProtocol(item.uri),
            )
          : VesperPlayerSource.local(uri: item.uri, label: item.label);
      await player.selectSource(source);
      if (!mounted || request != _request) return;
      final duration = player.snapshot.timeline.durationMs;
      if (resume &&
          item.position > 0 &&
          duration != null &&
          duration > item.position &&
          player.snapshot.timeline.isSeekable) {
        await player.seekToRatio(item.position / duration);
      }
      if (!mounted || request != _request) return;
      await player.play();
      if (!mounted || request != _request) return;
      setState(() {
        _enqueue(item);
        _recent.removeWhere((e) => e.uri == item.uri);
        _recent.insert(
          0,
          _RecentMedia(item.uri, item.label, resume ? item.position : 0),
        );
        if (_recent.length > 30) _recent.removeLast();
        _savedSecond = -1;
        _finished = false;
        _active = item.uri;
        _opening = null;
      });
      _saveHistory();
      _focus.requestFocus();
    } catch (e) {
      if (!mounted || request != _request) return;
      setState(() {
        _opening = null;
        _active = null;
      });
      _error(e);
    }
  }

  void _error(Object error) {
    if (!mounted) return;
    final m = ScaffoldMessenger.of(context);
    m.hideCurrentSnackBar();
    m.showSnackBar(
      SnackBar(
        content: Text(
          error is PlatformException
              ? error.message ?? error.code
              : error.toString(),
        ),
      ),
    );
  }

  Future<void> _file() async {
    try {
      final picked = await ExampleLocalMediaPicker.pickVideo();
      if (mounted && picked != null) {
        await _open(_entry(picked.uri, picked.label));
      }
    } catch (e) {
      _error(e);
    }
  }

  Future<void> _url() async {
    final url = await desktopUrlDialog(
      context,
      ExampleHostText.desktopOpenLink,
    );
    if (mounted && url != null) await _open(_entry(url));
  }

  Future<void> _closePlayer() async {
    _request++;
    _position(force: true);
    final player = _player;
    player?.snapshotListenable.removeListener(_position);
    setState(() {
      _active = null;
      _opening = null;
      _player = null;
      _queueOpen = false;
    });
    await player?.dispose();
  }

  Future<VesperDownloadManager> _createDownloadManager() =>
      VesperDownloadManager.create(
        configuration: const VesperDownloadConfiguration(
          runPostProcessorsOnCompletion: false,
        ),
      );

  void _forgetDownload(String path) {
    if (!mounted) return;
    final uri = Uri.file(path).toString();
    if (_opening?.uri == uri || (_opening == null && _active == uri)) {
      unawaited(_closePlayer().catchError(_error));
    }
    setState(() {
      _queue.removeWhere((item) => item.uri == uri);
      _recent.removeWhere((item) => item.uri == uri);
    });
    _saveHistory();
  }

  void _select(ExampleHostTab tab) {
    setState(() {
      _nav = _nav.selectTab(tab);
      if (tab == ExampleHostTab.downloads) {
        _downloads ??= _createDownloadManager();
      }
    });
    _focus.requestFocus();
  }

  void _stepPlaybackRate(int step) {
    final player = _player;
    if (player == null) return;
    const rates = <double>[0.5, 0.75, 1.0, 1.25, 1.5, 2.0];
    final current = player.snapshot.playbackRate;
    var index = rates.indexWhere((r) => (r - current).abs() < 0.05);
    if (index < 0) index = 2;
    final next = (index + step).clamp(0, rates.length - 1);
    unawaited(player.setPlaybackRate(rates[next]).catchError(_error));
  }

  @override
  void dispose() {
    _request++;
    _position(force: true);
    _desktopHost.setMethodCallHandler(null);
    _focus.dispose();
    _player?.snapshotListenable.removeListener(_position);
    unawaited(_player?.dispose());
    unawaited(_downloads?.then((m) => m.dispose(), onError: (Object _) {}));
    super.dispose();
  }

  static const List<ExampleHostTab> _tabs = <ExampleHostTab>[
    ExampleHostTab.play,
    ExampleHostTab.library,
    ExampleHostTab.downloads,
  ];

  bool get _hasPlayer =>
      _player != null && (_active != null || _opening != null);

  @override
  Widget build(BuildContext context) {
    final strings = ExampleHostStrings.of(context);
    final watching = _nav.tab == ExampleHostTab.play && _hasPlayer;
    return Theme(
      data: buildDesktopCinemaTheme(),
      child: CallbackShortcuts(
        bindings: <ShortcutActivator, VoidCallback>{
          const SingleActivator(LogicalKeyboardKey.keyO, meta: true): _file,
          const SingleActivator(LogicalKeyboardKey.keyL, meta: true): _url,
          const SingleActivator(LogicalKeyboardKey.keyF): () =>
              _invokeWindow('toggleFullscreen'),
          const SingleActivator(LogicalKeyboardKey.slash, shift: true): () =>
              showDesktopShortcutsDialog(context),
          if (watching) ...<ShortcutActivator, VoidCallback>{
            const SingleActivator(LogicalKeyboardKey.space): () =>
                _player?.togglePause().catchError(_error),
            const SingleActivator(LogicalKeyboardKey.arrowLeft): () =>
                _player?.seekBy(-10000).catchError(_error),
            const SingleActivator(LogicalKeyboardKey.arrowRight): () =>
                _player?.seekBy(10000).catchError(_error),
            const SingleActivator(LogicalKeyboardKey.bracketLeft): () =>
                _stepPlaybackRate(-1),
            const SingleActivator(LogicalKeyboardKey.bracketRight): () =>
                _stepPlaybackRate(1),
            if (_player?.capabilities.supportsSessionVolume == true) ...{
              const SingleActivator(LogicalKeyboardKey.keyM): () {
                final player = _player!;
                unawaited(
                  player.setMuted(!player.snapshot.muted).catchError(_error),
                );
              },
              for (final (key, delta) in const [
                (LogicalKeyboardKey.arrowUp, 0.05),
                (LogicalKeyboardKey.arrowDown, -0.05),
              ])
                SingleActivator(key): () {
                  final player = _player!;
                  final volume = (player.snapshot.volume + delta)
                      .clamp(0.0, 1.0)
                      .toDouble();
                  unawaited(player.setVolume(volume).catchError(_error));
                },
            },
            const SingleActivator(LogicalKeyboardKey.keyQ): () =>
                setState(() => _queueOpen = !_queueOpen),
            const SingleActivator(LogicalKeyboardKey.escape): () {
              if (_queueOpen) {
                setState(() => _queueOpen = false);
              } else if (_isFullscreen) {
                _invokeWindow('toggleFullscreen');
              }
            },
          },
        },
        child: Focus(
          focusNode: _focus,
          autofocus: true,
          child: Scaffold(
            backgroundColor: DesktopCinemaColors.canvasBg,
            body: Stack(
              fit: StackFit.expand,
              children: <Widget>[
                LayoutBuilder(
                  builder: (_, bounds) => _window(strings, bounds.maxWidth),
                ),
                if (_draggingFiles) _dropOverlay(strings),
              ],
            ),
          ),
        ),
      ),
    );
  }

  Widget _window(ExampleHostStrings s, double width) {
    final rail = exampleUsesNavigationRail(width);
    final canExpand = width >= 780;
    final tab = _nav.tab;
    final watching = tab == ExampleHostTab.play && _hasPlayer;

    final panes = Stack(
      fit: StackFit.expand,
      children: <Widget>[
        if (tab == ExampleHostTab.play)
          _hasPlayer ? _playingStage(s, canExpand: canExpand) : _home(s),
        if (tab == ExampleHostTab.library) _library(s),
        if (_downloads != null)
          Offstage(
            offstage: tab != ExampleHostTab.downloads,
            child: DesktopDownloads(
              manager: _downloads!,
              onPlay: (path, label) => _open(_entry(path, label)),
              onReveal: (path) =>
                  _desktopHost.invokeMethod<void>('revealFile', path),
              onRemoved: _forgetDownload,
              onError: _error,
              onRetry: () =>
                  setState(() => _downloads = _createDownloadManager()),
            ),
          ),
      ],
    );

    if (!rail) {
      return Column(
        children: <Widget>[
          if (!watching) _toolbar(s, hasRail: false, canExpand: false),
          Expanded(child: panes),
          if (!watching)
            Container(
              decoration: const BoxDecoration(
                color: DesktopCinemaColors.surfaceRail,
                border: Border(
                  top: BorderSide(color: DesktopCinemaColors.borderHairline),
                ),
              ),
              child: NavigationBar(
                backgroundColor: Colors.transparent,
                indicatorColor: DesktopCinemaColors.surfaceActive,
                selectedIndex: _tabs.indexOf(tab),
                onDestinationSelected: (i) => _select(_tabs[i]),
                destinations: <Widget>[
                  for (final d in _tabs)
                    NavigationDestination(
                      icon: Icon(
                        d.icon,
                        color: DesktopCinemaColors.textSecondary,
                      ),
                      selectedIcon: Icon(
                        d.selectedIcon,
                        color: DesktopCinemaColors.amber,
                      ),
                      label: s[d.textKey],
                    ),
                ],
              ),
            ),
        ],
      );
    }

    if (watching) {
      return panes;
    }

    return Row(
      children: <Widget>[
        _sidebar(s, _railOpen && canExpand),
        Expanded(
          child: Column(
            children: <Widget>[
              _toolbar(s, hasRail: true, canExpand: canExpand),
              Expanded(child: panes),
            ],
          ),
        ),
      ],
    );
  }

  Widget _toolbar(
    ExampleHostStrings s, {
    required bool hasRail,
    required bool canExpand,
  }) {
    final tab = _nav.tab;
    final collection = tab == ExampleHostTab.library
        ? _nav.openCollection
        : null;
    final title = collection == null
        ? s[tab.textKey]
        : s[exampleLibraryCollectionById(collection).titleKey];
    final leftInset = !hasRail && !_isFullscreen ? 80.0 : 16.0;

    return GestureDetector(
      behavior: HitTestBehavior.translucent,
      onPanStart: (_) => _invokeWindow('startWindowDrag'),
      onDoubleTap: () => _invokeWindow('zoomWindow'),
      child: Container(
        height: 52,
        padding: EdgeInsets.only(left: leftInset, right: 18),
        decoration: const BoxDecoration(
          border: Border(
            bottom: BorderSide(color: DesktopCinemaColors.borderHairline),
          ),
        ),
        child: Row(
          children: <Widget>[
            if (canExpand) ...<Widget>[
              DesktopGlassIconButton(
                icon: Icons.view_sidebar_outlined,
                tooltip: s[ExampleHostText.desktopSidebar],
                onPressed: () => setState(() => _railOpen = !_railOpen),
              ),
              const SizedBox(width: 6),
            ],
            if (collection != null) ...<Widget>[
              DesktopGlassIconButton(
                icon: Icons.arrow_back_rounded,
                tooltip: s[ExampleHostText.back],
                onPressed: () => setState(() => _nav = _nav.closeCollection()),
              ),
              const SizedBox(width: 8),
            ],
            Expanded(
              child: Text(
                title,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: const TextStyle(
                  fontSize: 15,
                  fontWeight: FontWeight.w600,
                  color: DesktopCinemaColors.textPrimary,
                ),
              ),
            ),
            DesktopPressScale(
              child: TextButton.icon(
                onPressed: _file,
                icon: const Icon(
                  Icons.folder_open_rounded,
                  size: 16,
                  color: DesktopCinemaColors.amber,
                ),
                label: Text(
                  s[ExampleHostText.desktopOpenFile],
                  style: const TextStyle(
                    fontSize: 12,
                    fontWeight: FontWeight.w500,
                    color: DesktopCinemaColors.textPrimary,
                  ),
                ),
              ),
            ),
            const SizedBox(width: 4),
            DesktopPressScale(
              child: TextButton.icon(
                onPressed: _url,
                icon: const Icon(
                  Icons.link_rounded,
                  size: 16,
                  color: DesktopCinemaColors.textSecondary,
                ),
                label: Text(
                  s[ExampleHostText.desktopOpenLink],
                  style: const TextStyle(
                    fontSize: 12,
                    fontWeight: FontWeight.w500,
                    color: DesktopCinemaColors.textSecondary,
                  ),
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }

  Widget _playingStage(ExampleHostStrings s, {required bool canExpand}) {
    final activeTitle =
        _opening?.label ??
        _recent.firstOrNull?.label ??
        s[ExampleHostText.tabPlay];
    return Stack(
      children: <Widget>[
        Positioned.fill(
          child: DesktopTransport(
            player: _player!,
            onError: _error,
            title: activeTitle,
            queueCount: _queue.length,
            queueOpen: _queueOpen,
            isFullscreen: _isFullscreen,
            canExpandRail: false,
            railOpen: false,
            onBack: _closePlayer,
            onOpenFile: _file,
            onOpenLink: _url,
            onToggleQueue: () => setState(() => _queueOpen = !_queueOpen),
            onToggleFullscreen: () => _invokeWindow('toggleFullscreen'),
            onShowShortcuts: () => showDesktopShortcutsDialog(context),
            onWindowDrag: () => _invokeWindow('startWindowDrag'),
            onWindowZoom: () => _invokeWindow('zoomWindow'),
          ),
        ),
        if (_opening != null)
          Center(
            child: Container(
              padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 12),
              decoration: BoxDecoration(
                color: DesktopCinemaColors.surfacePopover,
                borderRadius: BorderRadius.circular(14),
                border: Border.all(color: DesktopCinemaColors.borderHud),
                boxShadow: DesktopCinemaColors.hudShadows,
              ),
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: <Widget>[
                  const SizedBox(
                    width: 16,
                    height: 16,
                    child: CircularProgressIndicator(
                      strokeWidth: 2,
                      color: DesktopCinemaColors.amber,
                    ),
                  ),
                  const SizedBox(width: 12),
                  Text(
                    _opening!.label,
                    style: const TextStyle(
                      fontSize: 13,
                      fontWeight: FontWeight.w500,
                      color: DesktopCinemaColors.textPrimary,
                    ),
                  ),
                ],
              ),
            ),
          ),
        if (_queueOpen) _queueDrawer(s),
      ],
    );
  }

  Widget _queueDrawer(ExampleHostStrings s) {
    return Align(
      alignment: Alignment.centerRight,
      child: Padding(
        padding: const EdgeInsets.fromLTRB(0, 12, 12, 12),
        child: Container(
          width: 316,
          decoration: BoxDecoration(
            color: DesktopCinemaColors.surfaceDrawer,
            borderRadius: BorderRadius.circular(16),
            border: Border.all(color: DesktopCinemaColors.borderHud),
            boxShadow: DesktopCinemaColors.hudShadows,
          ),
          padding: const EdgeInsets.all(14),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: <Widget>[
              Row(
                children: <Widget>[
                  Text(
                    s[ExampleHostText.upNext],
                    style: const TextStyle(
                      fontSize: 14,
                      fontWeight: FontWeight.w600,
                      color: DesktopCinemaColors.textPrimary,
                    ),
                  ),
                  const SizedBox(width: 8),
                  Container(
                    padding: const EdgeInsets.symmetric(
                      horizontal: 6,
                      vertical: 2,
                    ),
                    decoration: BoxDecoration(
                      color: DesktopCinemaColors.surfaceSubtle,
                      borderRadius: BorderRadius.circular(5),
                    ),
                    child: Text(
                      '${_queue.length}',
                      style: const TextStyle(
                        fontSize: 11,
                        color: DesktopCinemaColors.textSecondary,
                        fontFeatures: <FontFeature>[
                          FontFeature.tabularFigures(),
                        ],
                      ),
                    ),
                  ),
                  const Spacer(),
                  DesktopGlassIconButton(
                    icon: Icons.close_rounded,
                    size: 28,
                    iconSize: 16,
                    tooltip: s[ExampleHostText.close],
                    onPressed: () => setState(() => _queueOpen = false),
                  ),
                ],
              ),
              const SizedBox(height: 10),
              Row(
                children: <Widget>[
                  Expanded(
                    child: OutlinedButton.icon(
                      onPressed: _file,
                      icon: const Icon(
                        Icons.add_rounded,
                        size: 16,
                        color: DesktopCinemaColors.amber,
                      ),
                      label: Text(s[ExampleHostText.desktopAddToQueue]),
                    ),
                  ),
                  const SizedBox(width: 8),
                  Expanded(
                    child: OutlinedButton.icon(
                      onPressed: _url,
                      icon: const Icon(Icons.link_rounded, size: 15),
                      label: Text(s[ExampleHostText.desktopOpenLink]),
                    ),
                  ),
                ],
              ),
              const SizedBox(height: 12),
              Expanded(
                child: _queue.isEmpty
                    ? Center(
                        child: Text(
                          s[ExampleHostText.queueEmptyTitle],
                          style: const TextStyle(
                            fontSize: 12,
                            color: DesktopCinemaColors.textSecondary,
                          ),
                        ),
                      )
                    : ListView.separated(
                        itemCount: _queue.length,
                        separatorBuilder: (_, _) => const SizedBox(height: 6),
                        itemBuilder: (_, index) {
                          final item = _queue[index];
                          final active = item.uri == _active;
                          return _DesktopQueueRow(
                            index: index,
                            label: item.label,
                            active: active,
                            activeStatus: s[ExampleHostText.nowPlaying],
                            onTap: () {
                              setState(() => _queueOpen = false);
                              _open(item);
                            },
                          );
                        },
                      ),
              ),
            ],
          ),
        ),
      ),
    );
  }

  Widget _library(ExampleHostStrings s) {
    final collections = exampleLibraryCollections
        .where((c) => !c.usesDolbyCatalog)
        .toList();
    return DesktopLibraryView(
      collections: collections,
      openCollection: _nav.openCollection,
      recentItems: <DesktopRecentItemViewData>[
        for (final item in _recent)
          DesktopRecentItemViewData(
            uri: item.uri,
            label: item.label,
            positionMs: item.position,
          ),
      ],
      onOpenCollection: (value) =>
          setState(() => _nav = _nav.showCollection(value)),
      onPlayItem: (item) {
        final source = exampleSources.firstWhere(
          (e) => e.titleKey == item.titleKey,
        );
        _open(_entry(source.uri, s[item.titleKey]));
      },
      onPlayRecent: (item) => _open(
        _RecentMedia(item.uri, item.label, item.positionMs),
        resume: true,
      ),
    );
  }

  Widget _sidebar(ExampleHostStrings s, bool expanded) {
    final topInset = _isFullscreen ? 14.0 : 44.0;
    return Container(
      width: expanded ? 200 : 76,
      decoration: const BoxDecoration(
        color: DesktopCinemaColors.surfaceRail,
        border: Border(
          right: BorderSide(color: DesktopCinemaColors.borderHairline),
        ),
      ),
      child: Column(
        children: <Widget>[
          GestureDetector(
            behavior: HitTestBehavior.translucent,
            onPanStart: (_) => _invokeWindow('startWindowDrag'),
            child: Padding(
              padding: EdgeInsets.fromLTRB(
                expanded ? 16 : 0,
                topInset,
                expanded ? 14 : 0,
                18,
              ),
              child: Row(
                mainAxisAlignment: expanded
                    ? MainAxisAlignment.start
                    : MainAxisAlignment.center,
                children: <Widget>[
                  const VesperBrandMark(size: 22),
                  if (expanded) ...<Widget>[
                    const SizedBox(width: 10),
                    const Text(
                      'Vesper',
                      style: TextStyle(
                        fontSize: 18,
                        fontWeight: FontWeight.w700,
                        letterSpacing: -0.6,
                        color: DesktopCinemaColors.textPrimary,
                      ),
                    ),
                  ],
                ],
              ),
            ),
          ),
          for (final tab in _tabs)
            _RailNavItem(
              label: s[tab.textKey],
              icon: tab.icon,
              selectedIcon: tab.selectedIcon,
              selected: tab == _nav.tab,
              expanded: expanded,
              onTap: () => _select(tab),
            ),
          const Spacer(),
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 14),
            child: Row(
              mainAxisAlignment: expanded
                  ? MainAxisAlignment.spaceBetween
                  : MainAxisAlignment.center,
              children: <Widget>[
                DesktopGlassIconButton(
                  icon: Icons.keyboard_rounded,
                  tooltip: s[ExampleHostText.desktopShortcuts],
                  onPressed: () => showDesktopShortcutsDialog(context),
                ),
                if (expanded) ...<Widget>[
                  const SizedBox(width: 8),
                  Expanded(
                    child: Text(
                      s[ExampleHostText.desktopScreeningRoom],
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      textAlign: TextAlign.end,
                      style: const TextStyle(
                        fontSize: 11,
                        color: DesktopCinemaColors.textMuted,
                      ),
                    ),
                  ),
                ],
              ],
            ),
          ),
        ],
      ),
    );
  }

  Widget _home(ExampleHostStrings s) {
    final recent = _recent.firstOrNull;
    return DecoratedBox(
      decoration: const BoxDecoration(
        gradient: LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: <Color>[Color(0xFF191A18), DesktopCinemaColors.canvasBg],
        ),
      ),
      child: Center(
        child: SingleChildScrollView(
          padding: const EdgeInsets.symmetric(horizontal: 32, vertical: 28),
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 700),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: <Widget>[
                if (recent != null) ...<Widget>[
                  _ContinueWatchingBanner(
                    label: recent.label,
                    positionMs: recent.position,
                    strings: s,
                    onResume: () => _open(recent, resume: true),
                  ),
                  const SizedBox(height: 18),
                ],
                DesktopDashedBorderBox(
                  radius: 20,
                  color: DesktopCinemaColors.borderStrong,
                  padding: const EdgeInsets.symmetric(
                    horizontal: 28,
                    vertical: 32,
                  ),
                  child: Column(
                    children: <Widget>[
                      Container(
                        width: 56,
                        height: 56,
                        decoration: BoxDecoration(
                          color: DesktopCinemaColors.surfaceActive,
                          borderRadius: BorderRadius.circular(16),
                          border: Border.all(
                            color: DesktopCinemaColors.amber.withValues(
                              alpha: 0.35,
                            ),
                          ),
                        ),
                        alignment: Alignment.center,
                        child: const VesperBrandMark(size: 26),
                      ),
                      const SizedBox(height: 16),
                      Text(
                        s[ExampleHostText.openMedia],
                        style: const TextStyle(
                          fontSize: 21,
                          fontWeight: FontWeight.w600,
                          color: DesktopCinemaColors.textPrimary,
                        ),
                      ),
                      const SizedBox(height: 6),
                      Text(
                        s[ExampleHostText.desktopDrop],
                        textAlign: TextAlign.center,
                        style: const TextStyle(
                          fontSize: 13,
                          color: DesktopCinemaColors.textSecondary,
                        ),
                      ),
                      const SizedBox(height: 22),
                      Wrap(
                        alignment: WrapAlignment.center,
                        spacing: 10,
                        runSpacing: 10,
                        children: <Widget>[
                          DesktopPressScale(
                            child: FilledButton(
                              onPressed: _file,
                              child: Row(
                                mainAxisSize: MainAxisSize.min,
                                children: <Widget>[
                                  const Icon(
                                    Icons.folder_open_rounded,
                                    size: 17,
                                  ),
                                  const SizedBox(width: 8),
                                  Text(s[ExampleHostText.desktopOpenFile]),
                                  const SizedBox(width: 8),
                                  const DesktopKbdChip('⌘O', onAmber: true),
                                ],
                              ),
                            ),
                          ),
                          DesktopPressScale(
                            child: OutlinedButton(
                              onPressed: _url,
                              child: Row(
                                mainAxisSize: MainAxisSize.min,
                                children: <Widget>[
                                  const Icon(Icons.link_rounded, size: 17),
                                  const SizedBox(width: 8),
                                  Text(s[ExampleHostText.desktopOpenLink]),
                                  const SizedBox(width: 8),
                                  const DesktopKbdChip('⌘L'),
                                ],
                              ),
                            ),
                          ),
                        ],
                      ),
                    ],
                  ),
                ),
                const SizedBox(height: 26),
                Text(
                  s[ExampleHostText.desktopFeaturedStreams],
                  style: const TextStyle(
                    fontSize: 13,
                    fontWeight: FontWeight.w600,
                    color: DesktopCinemaColors.textSecondary,
                  ),
                ),
                const SizedBox(height: 12),
                LayoutBuilder(
                  builder: (_, constraints) {
                    final wide = constraints.maxWidth >= 560;
                    final cardWidth = wide
                        ? (constraints.maxWidth - 20) / 3
                        : constraints.maxWidth;
                    return Wrap(
                      spacing: 10,
                      runSpacing: 10,
                      children: <Widget>[
                        for (final source in exampleSources)
                          SizedBox(
                            width: cardWidth,
                            child: _FeaturedStreamCard(
                              title: source.title(s),
                              subtitle: source.subtitle(s),
                              protocol: source.protocol.name.toUpperCase(),
                              onTap: () =>
                                  _open(_entry(source.uri, source.title(s))),
                            ),
                          ),
                      ],
                    );
                  },
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }

  Widget _dropOverlay(ExampleHostStrings s) {
    return IgnorePointer(
      child: Container(
        color: DesktopCinemaColors.canvasBg.withValues(alpha: 0.90),
        padding: const EdgeInsets.all(20),
        child: DesktopDashedBorderBox(
          radius: 18,
          strokeWidth: 2,
          color: DesktopCinemaColors.amber,
          backgroundColor: DesktopCinemaColors.surfaceActive.withValues(
            alpha: 0.45,
          ),
          child: Center(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: <Widget>[
                const Icon(
                  Icons.movie_creation_outlined,
                  size: 44,
                  color: DesktopCinemaColors.amber,
                ),
                const SizedBox(height: 14),
                Text(
                  s[ExampleHostText.desktopDropRelease],
                  style: const TextStyle(
                    fontSize: 18,
                    fontWeight: FontWeight.w600,
                    color: DesktopCinemaColors.textPrimary,
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

class _RailNavItem extends StatefulWidget {
  const _RailNavItem({
    required this.label,
    required this.icon,
    required this.selectedIcon,
    required this.selected,
    required this.expanded,
    required this.onTap,
  });

  final String label;
  final IconData icon;
  final IconData selectedIcon;
  final bool selected;
  final bool expanded;
  final VoidCallback onTap;

  @override
  State<_RailNavItem> createState() => _RailNavItemState();
}

class _RailNavItemState extends State<_RailNavItem> {
  bool _hovered = false;

  @override
  Widget build(BuildContext context) {
    final fg = widget.selected
        ? DesktopCinemaColors.amber
        : _hovered
        ? DesktopCinemaColors.textPrimary
        : DesktopCinemaColors.textSecondary;

    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 3),
      child: Semantics(
        selected: widget.selected,
        button: true,
        child: Tooltip(
          message: widget.expanded ? '' : widget.label,
          child: MouseRegion(
            cursor: SystemMouseCursors.click,
            onEnter: (_) => setState(() => _hovered = true),
            onExit: (_) => setState(() => _hovered = false),
            child: GestureDetector(
              onTap: widget.onTap,
              child: AnimatedContainer(
                duration: const Duration(milliseconds: 120),
                height: 40,
                padding: EdgeInsets.symmetric(
                  horizontal: widget.expanded ? 12 : 0,
                ),
                decoration: BoxDecoration(
                  color: widget.selected
                      ? DesktopCinemaColors.surfaceActive
                      : _hovered
                      ? DesktopCinemaColors.surfaceHover
                      : Colors.transparent,
                  borderRadius: BorderRadius.circular(10),
                  border: Border.all(
                    color: widget.selected
                        ? DesktopCinemaColors.amber.withValues(alpha: 0.35)
                        : Colors.transparent,
                  ),
                ),
                child: Row(
                  mainAxisAlignment: widget.expanded
                      ? MainAxisAlignment.start
                      : MainAxisAlignment.center,
                  children: <Widget>[
                    Icon(
                      widget.selected ? widget.selectedIcon : widget.icon,
                      size: 19,
                      color: fg,
                    ),
                    if (widget.expanded) ...<Widget>[
                      const SizedBox(width: 11),
                      Expanded(
                        child: Text(
                          widget.label,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: TextStyle(
                            fontSize: 13,
                            fontWeight: widget.selected
                                ? FontWeight.w600
                                : FontWeight.w500,
                            color: fg,
                          ),
                        ),
                      ),
                    ],
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class _ContinueWatchingBanner extends StatefulWidget {
  const _ContinueWatchingBanner({
    required this.label,
    required this.positionMs,
    required this.strings,
    required this.onResume,
  });

  final String label;
  final int positionMs;
  final ExampleHostStrings strings;
  final VoidCallback onResume;

  @override
  State<_ContinueWatchingBanner> createState() =>
      _ContinueWatchingBannerState();
}

class _ContinueWatchingBannerState extends State<_ContinueWatchingBanner> {
  bool _hovered = false;

  @override
  Widget build(BuildContext context) {
    final timeLabel = widget.positionMs > 0
        ? widget.strings.format(
            ExampleHostText.desktopResumeAt,
            <String, Object?>{'time': formatMillis(widget.positionMs)},
          )
        : widget.strings[ExampleHostText.desktopContinue];

    return MouseRegion(
      cursor: SystemMouseCursors.click,
      onEnter: (_) => setState(() => _hovered = true),
      onExit: (_) => setState(() => _hovered = false),
      child: DesktopPressScale(
        child: GestureDetector(
          onTap: widget.onResume,
          child: AnimatedContainer(
            duration: const Duration(milliseconds: 130),
            padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 13),
            decoration: BoxDecoration(
              color: _hovered
                  ? DesktopCinemaColors.surfaceActive
                  : DesktopCinemaColors.surfaceElevated,
              borderRadius: BorderRadius.circular(14),
              border: Border.all(
                color: _hovered
                    ? DesktopCinemaColors.amber.withValues(alpha: 0.50)
                    : DesktopCinemaColors.amber.withValues(alpha: 0.25),
              ),
            ),
            child: Row(
              children: <Widget>[
                Container(
                  width: 38,
                  height: 38,
                  decoration: BoxDecoration(
                    color: DesktopCinemaColors.amber,
                    borderRadius: BorderRadius.circular(10),
                  ),
                  child: const Icon(
                    Icons.play_arrow_rounded,
                    size: 22,
                    color: DesktopCinemaColors.amberInk,
                  ),
                ),
                const SizedBox(width: 14),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: <Widget>[
                      Text(
                        timeLabel,
                        style: const TextStyle(
                          fontSize: 11,
                          fontWeight: FontWeight.w600,
                          color: DesktopCinemaColors.amber,
                          fontFeatures: <FontFeature>[
                            FontFeature.tabularFigures(),
                          ],
                        ),
                      ),
                      const SizedBox(height: 2),
                      Text(
                        widget.label,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: const TextStyle(
                          fontSize: 14,
                          fontWeight: FontWeight.w600,
                          color: DesktopCinemaColors.textPrimary,
                        ),
                      ),
                    ],
                  ),
                ),
                const Icon(
                  Icons.chevron_right_rounded,
                  color: DesktopCinemaColors.textSecondary,
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

class _FeaturedStreamCard extends StatefulWidget {
  const _FeaturedStreamCard({
    required this.title,
    required this.subtitle,
    required this.protocol,
    required this.onTap,
  });

  final String title;
  final String subtitle;
  final String protocol;
  final VoidCallback onTap;

  @override
  State<_FeaturedStreamCard> createState() => _FeaturedStreamCardState();
}

class _FeaturedStreamCardState extends State<_FeaturedStreamCard> {
  bool _hovered = false;

  @override
  Widget build(BuildContext context) {
    return MouseRegion(
      cursor: SystemMouseCursors.click,
      onEnter: (_) => setState(() => _hovered = true),
      onExit: (_) => setState(() => _hovered = false),
      child: DesktopPressScale(
        child: GestureDetector(
          onTap: widget.onTap,
          child: AnimatedContainer(
            duration: const Duration(milliseconds: 130),
            padding: const EdgeInsets.all(14),
            decoration: BoxDecoration(
              color: _hovered
                  ? DesktopCinemaColors.surfaceHover
                  : DesktopCinemaColors.surfaceElevated,
              borderRadius: BorderRadius.circular(12),
              border: Border.all(
                color: _hovered
                    ? DesktopCinemaColors.amber.withValues(alpha: 0.45)
                    : DesktopCinemaColors.borderHairline,
              ),
            ),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: <Widget>[
                Row(
                  children: <Widget>[
                    Container(
                      padding: const EdgeInsets.symmetric(
                        horizontal: 6,
                        vertical: 2,
                      ),
                      decoration: BoxDecoration(
                        color: DesktopCinemaColors.surfaceActive,
                        borderRadius: BorderRadius.circular(5),
                      ),
                      child: Text(
                        widget.protocol,
                        style: const TextStyle(
                          fontSize: 10,
                          fontWeight: FontWeight.w600,
                          color: DesktopCinemaColors.amber,
                        ),
                      ),
                    ),
                    const Spacer(),
                    Icon(
                      Icons.play_circle_outline_rounded,
                      size: 17,
                      color: _hovered
                          ? DesktopCinemaColors.amber
                          : DesktopCinemaColors.textMuted,
                    ),
                  ],
                ),
                const SizedBox(height: 10),
                Text(
                  widget.title,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: const TextStyle(
                    fontSize: 13,
                    fontWeight: FontWeight.w600,
                    color: DesktopCinemaColors.textPrimary,
                  ),
                ),
                const SizedBox(height: 2),
                Text(
                  widget.subtitle,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: const TextStyle(
                    fontSize: 11,
                    color: DesktopCinemaColors.textSecondary,
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

class _DesktopQueueRow extends StatefulWidget {
  const _DesktopQueueRow({
    required this.index,
    required this.label,
    required this.active,
    required this.activeStatus,
    required this.onTap,
  });

  final int index;
  final String label;
  final bool active;
  final String activeStatus;
  final VoidCallback onTap;

  @override
  State<_DesktopQueueRow> createState() => _DesktopQueueRowState();
}

class _DesktopQueueRowState extends State<_DesktopQueueRow> {
  bool _hovered = false;

  @override
  Widget build(BuildContext context) {
    return MouseRegion(
      cursor: SystemMouseCursors.click,
      onEnter: (_) => setState(() => _hovered = true),
      onExit: (_) => setState(() => _hovered = false),
      child: GestureDetector(
        onTap: widget.onTap,
        child: AnimatedContainer(
          duration: const Duration(milliseconds: 120),
          padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 9),
          decoration: BoxDecoration(
            color: widget.active
                ? DesktopCinemaColors.surfaceActive
                : _hovered
                ? DesktopCinemaColors.surfaceHover
                : DesktopCinemaColors.surfaceElevated,
            borderRadius: BorderRadius.circular(10),
            border: Border.all(
              color: widget.active
                  ? DesktopCinemaColors.amber.withValues(alpha: 0.45)
                  : DesktopCinemaColors.borderHairline,
            ),
          ),
          child: Row(
            children: <Widget>[
              if (widget.active) ...<Widget>[
                Container(
                  width: 3,
                  height: 24,
                  decoration: BoxDecoration(
                    color: DesktopCinemaColors.amber,
                    borderRadius: BorderRadius.circular(999),
                  ),
                ),
                const SizedBox(width: 8),
              ],
              Container(
                width: 28,
                height: 28,
                decoration: BoxDecoration(
                  color: widget.active
                      ? DesktopCinemaColors.amber.withValues(alpha: 0.16)
                      : DesktopCinemaColors.surfaceSubtle,
                  borderRadius: BorderRadius.circular(7),
                ),
                alignment: Alignment.center,
                child: widget.active
                    ? const Icon(
                        Icons.graphic_eq_rounded,
                        size: 15,
                        color: DesktopCinemaColors.amber,
                      )
                    : Text(
                        '${widget.index + 1}'.padLeft(2, '0'),
                        style: const TextStyle(
                          fontSize: 11,
                          color: DesktopCinemaColors.textMuted,
                          fontFeatures: <FontFeature>[
                            FontFeature.tabularFigures(),
                          ],
                        ),
                      ),
              ),
              const SizedBox(width: 10),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: <Widget>[
                    Text(
                      widget.label,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: TextStyle(
                        fontSize: 13,
                        fontWeight: widget.active
                            ? FontWeight.w600
                            : FontWeight.w500,
                        color: DesktopCinemaColors.textPrimary,
                      ),
                    ),
                    if (widget.active)
                      Text(
                        widget.activeStatus,
                        style: const TextStyle(
                          fontSize: 11,
                          color: DesktopCinemaColors.amber,
                        ),
                      ),
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
