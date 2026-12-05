import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter/services.dart';
import 'package:vesper_player_platform_interface/vesper_player_platform_interface.dart';

part 'src/texture_session.dart';

/// Opt-in libmpv playback with an engine-owned Linux or Windows texture.
class VesperPlayerDesktop extends VesperUnsupportedPlayerPlatform
    implements VesperPlayerTextureProvider {
  static const _channel = MethodChannel(
    'io.github.umbrella22.vesper_player/desktop_texture',
  );
  static void registerWith() =>
      VesperPlayerPlatform.instance = VesperPlayerDesktop();
  final _players = <String, _TextureSession>{};
  int _nextId = 0;
  _TextureSession _player(String id) =>
      _players[id] ?? (throw StateError('Player has been disposed'));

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
  }) async {
    if (renderSurfaceKind == VesperPlayerRenderSurfaceKind.surfaceView ||
        benchmarkConfiguration.hasOverrides ||
        sourceNormalizerConfiguration.hasOverrides ||
        frameProcessorConfiguration.hasOverrides ||
        nativeFramePipelineConfiguration.hasOverrides ||
        trackPreferencePolicy.toMap().isNotEmpty ||
        preloadBudgetPolicy.toMap().isNotEmpty ||
        jsonEncode(resiliencePolicy.toMap()) !=
            jsonEncode(const VesperPlaybackResiliencePolicy().toMap())) {
      throw VesperUnsupportedError(
        'This configuration is unavailable on the desktop texture backend.',
      );
    }
    if (initialSource != null) _sourceArguments(initialSource);
    final texture = await _channel.invokeMethod<int>('create');
    if (texture == null) throw StateError('Video texture registration failed');
    final id = 'desktop-${++_nextId}';
    final player = _TextureSession(
      id,
      texture,
      initialSource,
      keepScreenOnDuringPlayback,
    );
    _players[id] = player;
    return VesperPlatformCreateResult(playerId: id, snapshot: player.snapshot);
  }

  @override
  int? videoTextureId(String playerId) => _players[playerId]?.texture;
  @override
  Stream<VesperPlayerEvent> eventsFor(String playerId) =>
      _player(playerId).events.stream;
  @override
  Future<void> initialize(String playerId) => _player(playerId).initialize();
  @override
  Future<void> selectSource(String playerId, VesperPlayerSource source) =>
      _player(playerId).open(source);
  @override
  Future<void> dispose(String playerId) async =>
      _players.remove(playerId)?.dispose();
  @override
  Future<void> refreshPlayer(String playerId) => _player(playerId).refresh();
  @override
  Future<VesperTimeline?> sampleTimeline(String playerId) =>
      _player(playerId).sample();
  @override
  Future<void> play(String playerId) => _player(playerId).command('play');
  @override
  Future<void> pause(String playerId) => _player(playerId).command('pause');
  @override
  Future<void> togglePause(String playerId) =>
      _player(playerId).command('togglePause');
  @override
  Future<void> stop(String playerId) => _player(playerId).command('stop');
  @override
  Future<void> seekBy(String playerId, int deltaMs) =>
      _player(playerId).command('seekBy', {'deltaMs': deltaMs});
  @override
  Future<void> seekToRatio(String playerId, double ratio) =>
      _player(playerId).command('seekToRatio', {'ratio': ratio});
  @override
  Future<void> setPlaybackRate(String playerId, double rate) =>
      _player(playerId).command('setPlaybackRate', {'rate': rate});
  @override
  Future<void> setVolume(String playerId, double volume) =>
      _player(playerId).setAudio(volume: volume);
  @override
  Future<void> setMuted(String playerId, bool muted) =>
      _player(playerId).setAudio(muted: muted);
  @override
  Future<void> setVideoTrackSelection(
    String playerId,
    VesperTrackSelection selection,
  ) =>
      _player(playerId)
          .command('setVideoTrackSelection', {'selection': selection.toMap()});
  @override
  Future<void> setAudioTrackSelection(
    String playerId,
    VesperTrackSelection selection,
  ) =>
      _player(playerId)
          .command('setAudioTrackSelection', {'selection': selection.toMap()});
  @override
  Future<void> setSubtitleTrackSelection(
    String playerId,
    VesperTrackSelection selection,
  ) =>
      _player(playerId).command(
          'setSubtitleTrackSelection', {'selection': selection.toMap()});
  @override
  Future<void> updateViewport(
    String playerId,
    VesperPlayerViewport viewport,
  ) async =>
      _player(playerId).setViewport(viewport);
  @override
  Future<void> clearViewport(String playerId) async =>
      _players[playerId]?.setViewport(null);
  @override
  Future<void> setKeepScreenOnDuringPlayback(
    String playerId,
    bool enabled,
  ) async {
    final player = _player(playerId);
    player.keepAwake = enabled;
    await player.syncAwake();
  }

  @override
  Future<void> clearSystemPlayback(String playerId) async {}
  @override
  Future<VesperSystemPlaybackPermissionStatus>
      getSystemPlaybackPermissionStatus() async =>
          VesperSystemPlaybackPermissionStatus.notRequired;
  @override
  Future<VesperSystemPlaybackPermissionStatus>
      requestSystemPlaybackPermissions() => getSystemPlaybackPermissionStatus();
  @override
  Future<void> setPictureInPictureConfiguration(
    String playerId,
    VesperPictureInPictureConfiguration configuration,
  ) async {
    if (configuration.enabled)
      throw VesperUnsupportedError('Picture in picture is unavailable.');
  }
}

Map<String, Object?> _sourceArguments(VesperPlayerSource source) {
  source.toMap();
  if (source.drmConfiguration != null) {
    throw VesperUnsupportedError('DRM is unavailable.');
  }
  var path = source.uri;
  final uri = Uri.tryParse(path);
  final file = File(path);
  if (uri?.isScheme('file') == true) {
    path = uri!.toFilePath(windows: Platform.isWindows);
  } else if (!file.isAbsolute &&
      !(uri != null &&
          (uri.isScheme('https') || uri.isScheme('http')) &&
          uri.hasAuthority)) {
    throw VesperUnsupportedError(
      'Select an absolute file path or HTTP(S) source.',
    );
  }
  if (path.contains('\u0000')) throw ArgumentError('Invalid source path.');
  final localDash = source.protocol == VesperPlayerSourceProtocol.dash &&
      File(path).isAbsolute;
  if (!localDash &&
      source.headers.isNotEmpty &&
      const {
        VesperPlayerSourceProtocol.dash,
        VesperPlayerSourceProtocol.hls,
        VesperPlayerSourceProtocol.flv,
      }.contains(source.protocol)) {
    throw VesperUnsupportedError(
      'Custom headers require a local DASH manifest or progressive source.',
    );
  }
  return {
    'uri': path,
    'options': {
      'localDash': localDash,
      'headers': source.headers,
      'externalSubtitles':
          source.externalSubtitles.map((s) => s.toMap()).toList(),
    },
  };
}
