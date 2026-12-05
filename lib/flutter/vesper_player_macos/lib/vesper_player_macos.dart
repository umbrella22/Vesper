import 'package:flutter/services.dart';
import 'package:vesper_player_platform_interface/method_channel_platform_base.dart';
import 'package:vesper_player_platform_interface/vesper_player_platform_interface.dart';

/// Opt-in desktop implementation backed by Vesper's libmpv session.
class VesperPlayerMacos extends VesperMethodChannelPlatformBase {
  VesperPlayerMacos._()
      : super(
          methodChannel: const MethodChannel(_channel),
          eventChannel: const EventChannel('$_channel/events'),
          downloadEventChannel: const EventChannel('$_channel/download_events'),
          sequenceEventChannel: const EventChannel('$_channel/sequence_events'),
        );

  static const String _channel = 'io.github.umbrella22.vesper_player';

  static void registerWith() {
    VesperPlayerPlatform.instance = VesperPlayerMacos._();
  }
}
