part of '../vesper_player_desktop.dart';

class _TextureSession {
  _TextureSession(this.id, this.texture, this.source, this.keepAwake);
  static const _channel = VesperPlayerDesktop._channel;
  final String id;
  final int texture;
  VesperPlayerSource? source;
  bool keepAwake;
  bool _awake = false;
  final events = StreamController<VesperPlayerEvent>.broadcast();
  final _pending =
      <int, ({String method, Completer<Map<String, dynamic>?> reply})>{};
  final _pollClock = Stopwatch()..start();
  Timer? _timer;
  bool _draining = false, _ready = false, _closed = false;
  Future<void>? _opening;
  int _epoch = 0, _serial = 0;
  double _volume = 1;
  bool _muted = false;
  Map<String, dynamic> _runtime = {};
  Map<String, Object?>? _first, _dimensions, _error;
  VesperPlayerViewport? _viewport;

  VesperPlayerSnapshot get snapshot => VesperPlayerSnapshot.fromMap({
        ..._runtime,
        'title': source?.label ?? 'Vesper',
        'sourceLabel': source?.label ?? '',
        'backendFamily': 'desktopLibmpv',
        'volume': _volume,
        'muted': _muted,
        'hasVideoSurface': _viewport != null,
        'viewport': _viewport?.toMap(),
        'videoPresentation': _dimensions,
        'lastError': _error,
        'playbackDiagnostics': {'playbackEpoch': _epoch, 'firstFrame': _first},
        'capabilities': {
          'isExperimental': true,
          'supportsLocalFiles': true,
          'supportsRemoteUrls': true,
          'supportsSessionVolume': true,
          'supportsTrackCatalog': true,
          'supportsAudioTrackSelection': true,
          'supportsVideoTrackSelection': true,
          'supportsSubtitleTrackSelection': true,
          'supportsPlaybackRate': true,
          'supportsDashStaticVod': _runtime['hasDashManifestTracks'] == true,
          'supportsDashManifestTrackCatalog':
              _runtime['hasDashManifestTracks'] == true,
        },
      });
  void _publish() {
    if (_closed) return;
    events.add(VesperPlayerSnapshotEvent(playerId: id, snapshot: snapshot));
    unawaited(syncAwake());
  }

  Future<void> syncAwake() async {
    final wanted = !_closed &&
        _error == null &&
        keepAwake &&
        _viewport != null &&
        _runtime['playbackState'] == 'playing';
    if (_awake == wanted) return;
    _awake = wanted;
    await _channel.invokeMethod<void>('keepAwake', {
      'texture': texture,
      'enabled': wanted,
    });
  }

  void setViewport(VesperPlayerViewport? viewport) {
    _viewport = viewport;
    _publish();
  }

  Future<void> initialize() =>
      _opening ??
      (_ready || source == null ? Future<void>.value() : open(source!));
  Future<void> open(VesperPlayerSource next) {
    final arguments = _sourceArguments(next);
    _cancelPending();
    _epoch++;
    source = next;
    _ready = false;
    _runtime = {};
    _first = null;
    _dimensions = null;
    _error = null;
    _publish();
    final epoch = _epoch;
    return _opening =
        _send('open', {...arguments, 'volume': _volume, 'muted': _muted})
            .then<void>((_) {
      if (_epoch == epoch && !_closed && _error == null) {
        _ready = true;
        _schedule();
      }
    }).whenComplete(() {
      if (_epoch == epoch) _opening = null;
    });
  }

  void _cancelPending() {
    for (final entry in _pending.entries) {
      entry.value.reply.completeError(
        vesperMapPlatformException(
          PlatformException(
            code: 'cancelled',
            message: 'The media source changed.',
            details: {
              'code': 'cancelled',
              'category': 'playback',
              'details': {
                'commandId': entry.key,
                'sourceEpoch': _epoch,
                'commandReason': 'source_changed',
                'obsolete': true,
              },
            },
          ),
        ),
      );
    }
    _pending.clear();
  }

  Future<Map<String, dynamic>?> _send(
    String method, [
    Map<String, Object?> args = const {},
  ]) {
    if (_closed) return Future.error(StateError('Player has been disposed'));
    final serial = ++_serial;
    final completer = Completer<Map<String, dynamic>?>();
    _pending[serial] = (method: method, reply: completer);
    final wire = jsonEncode({
      'epoch': _epoch,
      'id': serial,
      'method': method,
      'args': args,
    });
    _channel.invokeMethod<void>('submit', {
      'texture': texture,
      'wire': wire
    }).catchError((Object e, StackTrace stack) {
      _pending.remove(serial)?.reply.completeError(e, stack);
    });
    _schedule(soon: true);
    return completer.future;
  }

  Future<void> command(
    String method, [
    Map<String, Object?> args = const {},
  ]) async {
    await _send(method, args);
  }

  Future<void> refresh() async {
    if (_ready) {
      await command('refreshPlayer');
    } else {
      _publish();
    }
  }

  Future<VesperTimeline?> sample() async {
    if (!_ready) return null;
    final epoch = _epoch;
    final data = await _send('sampleTimeline');
    if (data == null) return null;
    if (data['changed'] == true && epoch == _epoch) await refresh();
    return VesperTimeline.fromSampleMap(vesperDecodeMap(data['timeline']));
  }

  Future<void> setAudio({double? volume, bool? muted}) async {
    if (volume != null && (!volume.isFinite || volume < 0 || volume > 1)) {
      throw ArgumentError.value(volume, 'volume');
    }
    if (_ready || _opening != null) {
      await command(
        volume != null ? 'setVolume' : 'setMuted',
        volume != null ? {'volume': volume} : {'muted': muted},
      );
    } else {
      if (volume != null) _volume = (volume * 100).round() / 100;
      if (muted != null) _muted = muted;
      _publish();
    }
  }

  void _schedule({bool soon = false}) {
    if (_closed || _draining || (!soon && _timer != null)) return;
    _timer?.cancel();
    _timer = Timer(
      Duration(milliseconds: soon || _pending.isNotEmpty ? 16 : 150),
      _drain,
    );
  }

  Future<void> _drain() async {
    _timer = null;
    _draining = true;
    try {
      final wire = await _channel.invokeMethod<String>('drain', {
        'texture': texture,
      });
      if (_closed) return;
      if (wire != null) {
        for (final message
            in (jsonDecode(wire) as List).cast<Map<String, dynamic>>()) {
          if (message['epoch'] == _epoch) _receive(message);
        }
      }
      if (_ready && _pending.isEmpty && _pollClock.elapsedMilliseconds >= 150) {
        _pollClock.reset();
        final epoch = _epoch;
        unawaited(
          command('poll').catchError((Object error) {
            if (!_closed && epoch == _epoch) _fail(error.toString());
          }),
        );
      }
    } catch (error, stack) {
      if (!_closed) {
        for (final request in _pending.values) {
          request.reply.completeError(error, stack);
        }
        _pending.clear();
        _fail(error.toString());
      }
    } finally {
      _draining = false;
      if (_ready || _pending.isNotEmpty) _schedule();
    }
  }

  void _receive(Map<String, dynamic> message) {
    if (message.containsKey('surfaceError')) {
      _fail(message['surfaceError'] as String);
      unawaited(command('pause').catchError((Object _) {}));
      return;
    }
    if (message.containsKey('width')) {
      _dimensions = {
        'displayWidth': message['width'],
        'displayHeight': message['height'],
      };
      final first = _first == null;
      _first ??= {
        'kind': 'flutterTextureAcquired',
        'playbackEpoch': _epoch,
        'elapsedSinceLoadStartMs': message['elapsedMs'],
      };
      _publish();
      if (first)
        events.add(
          VesperPlayerEvent.fromMap({
            'playerId': id,
            'type': 'firstFrame',
            'observation': _first,
          }),
        );
      return;
    }
    final request = _pending.remove(message['id']);
    if (request == null) return;
    final reply = message['reply'] as Map;
    if (reply['error'] case final String error) {
      request.reply.completeError(
        PlatformException(code: 'backendFailure', message: error),
      );
      return;
    }
    final value = reply['value'] as Map<String, dynamic>?;
    if (value != null && request.method != 'sampleTimeline') {
      _runtime = value;
      _volume = (value['volume'] as num).toDouble();
      _muted = value['muted'] as bool;
      _publish();
    }
    request.reply.complete(value);
  }

  void _fail(String message) {
    _ready = false;
    _error = {
      'category': 'playback',
      'code': 'backendFailure',
      'message': message,
      'retriable': false,
    };
    unawaited(syncAwake());
    events.add(
      VesperPlayerEvent.fromMap({
        'type': 'error',
        'playerId': id,
        'error': _error,
        'snapshot': snapshot.toMap(),
      }),
    );
  }

  Future<void> dispose() async {
    _closed = true;
    _timer?.cancel();
    _cancelPending();
    try {
      await _channel.invokeMethod<void>('dispose', {'texture': texture});
    } finally {
      await events.close();
    }
  }
}
