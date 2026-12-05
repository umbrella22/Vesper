import 'package:material_ui/material_ui.dart';

import '../desktop/desktop_theme.dart';
import '../desktop/desktop_widgets.dart';
import 'example_host_strings.dart';

Future<String?> desktopUrlDialog(BuildContext context, ExampleHostText title) {
  final s = ExampleHostStrings.of(context);
  String value = '';
  String? error;
  return showDialog<String>(
    context: context,
    builder: (ctx) => StatefulBuilder(
      builder: (ctx, update) {
        void submit() {
          final uri = Uri.tryParse(value.trim());
          if (uri == null ||
              !<String>{'http', 'https'}.contains(uri.scheme) ||
              uri.host.isEmpty) {
            update(() => error = s[ExampleHostText.urlErrorInvalid]);
            return;
          }
          Navigator.pop(ctx, uri.toString());
        }

        return Dialog(
          backgroundColor: DesktopCinemaColors.surfaceElevated,
          shape: RoundedRectangleBorder(
            borderRadius: BorderRadius.circular(16),
            side: const BorderSide(color: DesktopCinemaColors.borderHud),
          ),
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 440),
            child: Padding(
              padding: const EdgeInsets.all(20),
              child: Column(
                mainAxisSize: MainAxisSize.min,
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: <Widget>[
                  Row(
                    children: <Widget>[
                      Container(
                        width: 32,
                        height: 32,
                        decoration: BoxDecoration(
                          color: DesktopCinemaColors.surfaceActive,
                          borderRadius: BorderRadius.circular(8),
                        ),
                        child: const Icon(
                          Icons.link_rounded,
                          size: 17,
                          color: DesktopCinemaColors.amber,
                        ),
                      ),
                      const SizedBox(width: 10),
                      Expanded(
                        child: Text(
                          s[title],
                          style: const TextStyle(
                            fontSize: 15,
                            fontWeight: FontWeight.w600,
                            color: DesktopCinemaColors.textPrimary,
                          ),
                        ),
                      ),
                      DesktopGlassIconButton(
                        icon: Icons.close_rounded,
                        size: 28,
                        iconSize: 16,
                        onPressed: () => Navigator.pop(ctx),
                      ),
                    ],
                  ),
                  const SizedBox(height: 16),
                  TextField(
                    autofocus: true,
                    style: const TextStyle(
                      fontSize: 13,
                      color: DesktopCinemaColors.textPrimary,
                    ),
                    onChanged: (v) {
                      value = v;
                      if (error != null) update(() => error = null);
                    },
                    onSubmitted: (_) => submit(),
                    decoration: InputDecoration(
                      hintText: 'https://example.com/stream.m3u8',
                      errorText: error,
                      filled: true,
                      fillColor: DesktopCinemaColors.surfaceSubtle,
                      hintStyle: const TextStyle(
                        color: DesktopCinemaColors.textMuted,
                      ),
                      border: OutlineInputBorder(
                        borderRadius: BorderRadius.circular(10),
                        borderSide: const BorderSide(
                          color: DesktopCinemaColors.borderHairline,
                        ),
                      ),
                      enabledBorder: OutlineInputBorder(
                        borderRadius: BorderRadius.circular(10),
                        borderSide: const BorderSide(
                          color: DesktopCinemaColors.borderHairline,
                        ),
                      ),
                      focusedBorder: OutlineInputBorder(
                        borderRadius: BorderRadius.circular(10),
                        borderSide: const BorderSide(
                          color: DesktopCinemaColors.amber,
                          width: 1.5,
                        ),
                      ),
                    ),
                  ),
                  const SizedBox(height: 18),
                  Row(
                    mainAxisAlignment: MainAxisAlignment.end,
                    children: <Widget>[
                      TextButton(
                        onPressed: () => Navigator.pop(ctx),
                        child: Text(s[ExampleHostText.cancel]),
                      ),
                      const SizedBox(width: 8),
                      DesktopPressScale(
                        child: FilledButton(
                          style: FilledButton.styleFrom(
                            backgroundColor: DesktopCinemaColors.amber,
                            foregroundColor: DesktopCinemaColors.amberInk,
                            shape: RoundedRectangleBorder(
                              borderRadius: BorderRadius.circular(9),
                            ),
                          ),
                          onPressed: submit,
                          child: Text(s[title]),
                        ),
                      ),
                    ],
                  ),
                ],
              ),
            ),
          ),
        );
      },
    ),
  );
}
