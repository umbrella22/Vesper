import 'package:material_ui/material_ui.dart';

export 'src/app/player_host_app.dart';
import 'src/app/player_host_app.dart';

void main(List<String> arguments) {
  final media = arguments.where(
    (arg) =>
        arg.startsWith('/') ||
        arg.startsWith('file://') ||
        arg.startsWith('https://') ||
        arg.startsWith('http://'),
  );
  runApp(VesperFlutterHostApp(desktopSource: media.firstOrNull));
}
