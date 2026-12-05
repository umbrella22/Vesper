import 'package:material_ui/material_ui.dart';

import '../shell/example_host_strings.dart';
import 'desktop_theme.dart';

/// Crisp geometric Vesper V-prism emblem shared with the Screening Room prototype.
class VesperBrandMark extends StatelessWidget {
  const VesperBrandMark({
    super.key,
    this.size = 24,
    this.color = DesktopCinemaColors.amber,
  });

  final double size;
  final Color color;

  @override
  Widget build(BuildContext context) {
    return CustomPaint(
      size: Size.square(size),
      painter: _VesperMarkPainter(color),
    );
  }
}

class _VesperMarkPainter extends CustomPainter {
  const _VesperMarkPainter(this.color);

  final Color color;

  @override
  void paint(Canvas canvas, Size size) {
    final w = size.width;
    final h = size.height;
    final path = Path()
      ..moveTo(w * 0.04, h * 0.14)
      ..lineTo(w * 0.34, h * 0.14)
      ..lineTo(w * 0.50, h * 0.55)
      ..lineTo(w * 0.66, h * 0.14)
      ..lineTo(w * 0.96, h * 0.14)
      ..lineTo(w * 0.50, h * 0.90)
      ..close();
    canvas.drawPath(
      path,
      Paint()
        ..color = color
        ..style = PaintingStyle.fill
        ..isAntiAlias = true,
    );
  }

  @override
  bool shouldRepaint(_VesperMarkPainter oldDelegate) =>
      oldDelegate.color != color;
}

/// Subtle tactile press feedback (`scale(0.96)`) for desktop buttons.
class DesktopPressScale extends StatefulWidget {
  const DesktopPressScale({
    super.key,
    required this.child,
    this.enabled = true,
  });

  final Widget child;
  final bool enabled;

  @override
  State<DesktopPressScale> createState() => _DesktopPressScaleState();
}

class _DesktopPressScaleState extends State<DesktopPressScale> {
  bool _pressed = false;

  @override
  Widget build(BuildContext context) {
    return Listener(
      onPointerDown: widget.enabled
          ? (_) => setState(() => _pressed = true)
          : null,
      onPointerUp: (_) {
        if (_pressed) setState(() => _pressed = false);
      },
      onPointerCancel: (_) {
        if (_pressed) setState(() => _pressed = false);
      },
      child: AnimatedScale(
        scale: _pressed ? 0.96 : 1.0,
        duration: const Duration(milliseconds: 95),
        curve: Curves.easeOutCubic,
        child: widget.child,
      ),
    );
  }
}

class DesktopGlassIconButton extends StatefulWidget {
  const DesktopGlassIconButton({
    super.key,
    required this.icon,
    required this.onPressed,
    this.tooltip,
    this.active = false,
    this.size = 34,
    this.iconSize = 18,
  });

  final IconData icon;
  final VoidCallback? onPressed;
  final String? tooltip;
  final bool active;
  final double size;
  final double iconSize;

  @override
  State<DesktopGlassIconButton> createState() => _DesktopGlassIconButtonState();
}

class _DesktopGlassIconButtonState extends State<DesktopGlassIconButton> {
  bool _hovered = false;

  @override
  Widget build(BuildContext context) {
    final enabled = widget.onPressed != null;
    final bg = widget.active
        ? DesktopCinemaColors.amber.withValues(alpha: 0.16)
        : _hovered && enabled
        ? DesktopCinemaColors.surfaceHover
        : Colors.transparent;
    final fg = widget.active
        ? DesktopCinemaColors.amber
        : !enabled
        ? DesktopCinemaColors.textMuted
        : _hovered
        ? DesktopCinemaColors.textPrimary
        : DesktopCinemaColors.textSecondary;

    Widget button = MouseRegion(
      cursor: enabled ? SystemMouseCursors.click : SystemMouseCursors.basic,
      onEnter: (_) => setState(() => _hovered = true),
      onExit: (_) => setState(() => _hovered = false),
      child: DesktopPressScale(
        enabled: enabled,
        child: GestureDetector(
          behavior: HitTestBehavior.opaque,
          onTap: widget.onPressed,
          child: AnimatedContainer(
            duration: const Duration(milliseconds: 120),
            width: widget.size,
            height: widget.size,
            decoration: BoxDecoration(
              color: bg,
              borderRadius: BorderRadius.circular(8),
              border: widget.active
                  ? Border.all(
                      color: DesktopCinemaColors.amber.withValues(alpha: 0.40),
                    )
                  : null,
            ),
            alignment: Alignment.center,
            child: Icon(widget.icon, size: widget.iconSize, color: fg),
          ),
        ),
      ),
    );

    if (widget.tooltip != null) {
      button = Tooltip(message: widget.tooltip!, child: button);
    }
    return button;
  }
}

class DesktopKbdChip extends StatelessWidget {
  const DesktopKbdChip(this.text, {super.key, this.onAmber = false});

  final String text;
  final bool onAmber;

  @override
  Widget build(BuildContext context) {
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 2),
      decoration: BoxDecoration(
        color: onAmber
            ? DesktopCinemaColors.amberInk.withValues(alpha: 0.14)
            : DesktopCinemaColors.textPrimary.withValues(alpha: 0.05),
        borderRadius: BorderRadius.circular(5),
        border: Border.all(
          color: onAmber
              ? DesktopCinemaColors.amberInk.withValues(alpha: 0.20)
              : DesktopCinemaColors.borderHud,
        ),
      ),
      child: Text(
        text,
        style: TextStyle(
          fontSize: 10,
          height: 1.2,
          fontWeight: FontWeight.w600,
          fontFeatures: const <FontFeature>[FontFeature.tabularFigures()],
          color: onAmber
              ? DesktopCinemaColors.amberInk
              : DesktopCinemaColors.textSecondary,
        ),
      ),
    );
  }
}

class DesktopDashedBorderBox extends StatelessWidget {
  const DesktopDashedBorderBox({
    super.key,
    required this.child,
    this.radius = 18,
    this.color = DesktopCinemaColors.borderHud,
    this.backgroundColor = DesktopCinemaColors.surfaceElevated,
    this.strokeWidth = 1.2,
    this.padding = EdgeInsets.zero,
  });

  final Widget child;
  final double radius;
  final Color color;
  final Color backgroundColor;
  final double strokeWidth;
  final EdgeInsetsGeometry padding;

  @override
  Widget build(BuildContext context) {
    return CustomPaint(
      painter: _DashedRoundedRectPainter(
        radius: radius,
        color: color,
        strokeWidth: strokeWidth,
      ),
      child: Container(
        decoration: BoxDecoration(
          color: backgroundColor,
          borderRadius: BorderRadius.circular(radius),
        ),
        padding: padding,
        child: child,
      ),
    );
  }
}

class _DashedRoundedRectPainter extends CustomPainter {
  const _DashedRoundedRectPainter({
    required this.radius,
    required this.color,
    required this.strokeWidth,
  });

  final double radius;
  final Color color;
  final double strokeWidth;

  @override
  void paint(Canvas canvas, Size size) {
    final rect = Offset.zero & size;
    final rrect = RRect.fromRectAndRadius(
      rect.deflate(strokeWidth / 2),
      Radius.circular(radius),
    );
    final path = Path()..addRRect(rrect);
    final paint = Paint()
      ..color = color
      ..style = PaintingStyle.stroke
      ..strokeWidth = strokeWidth;

    const dashLength = 7.0;
    const gapLength = 5.0;
    for (final metric in path.computeMetrics()) {
      double distance = 0;
      while (distance < metric.length) {
        final next = (distance + dashLength).clamp(0.0, metric.length);
        canvas.drawPath(metric.extractPath(distance, next), paint);
        distance += dashLength + gapLength;
      }
    }
  }

  @override
  bool shouldRepaint(_DashedRoundedRectPainter oldDelegate) =>
      oldDelegate.radius != radius ||
      oldDelegate.color != color ||
      oldDelegate.strokeWidth != strokeWidth;
}

Future<void> showDesktopShortcutsDialog(BuildContext context) {
  final s = ExampleHostStrings.of(context);
  return showDialog<void>(
    context: context,
    builder: (ctx) => _DesktopShortcutsDialog(strings: s),
  );
}

class _DesktopShortcutsDialog extends StatelessWidget {
  const _DesktopShortcutsDialog({required this.strings});

  final ExampleHostStrings strings;

  @override
  Widget build(BuildContext context) {
    final rows = <(String, String)>[
      ('Space', strings[ExampleHostText.tabPlay]),
      ('← / →', strings[ExampleHostText.desktopBackSeconds]),
      ('[ / ]', strings[ExampleHostText.sheetSpeedTitle]),
      ('↑ / ↓', strings[ExampleHostText.desktopVolume]),
      ('M', strings[ExampleHostText.desktopMute]),
      ('F', strings[ExampleHostText.desktopFullscreen]),
      ('Q', strings[ExampleHostText.upNext]),
      ('⌘O', strings[ExampleHostText.desktopOpenFile]),
      ('⌘L', strings[ExampleHostText.desktopOpenLink]),
      ('Esc', strings[ExampleHostText.close]),
    ];

    return Dialog(
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 400),
        child: Padding(
          padding: const EdgeInsets.all(20),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: <Widget>[
              Row(
                children: <Widget>[
                  const Icon(
                    Icons.keyboard_rounded,
                    size: 18,
                    color: DesktopCinemaColors.amber,
                  ),
                  const SizedBox(width: 10),
                  Expanded(
                    child: Text(
                      strings[ExampleHostText.desktopShortcuts],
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
                    onPressed: () => Navigator.of(context).pop(),
                  ),
                ],
              ),
              const SizedBox(height: 16),
              for (final (keys, label) in rows)
                Padding(
                  padding: const EdgeInsets.symmetric(vertical: 5),
                  child: Row(
                    children: <Widget>[
                      Expanded(
                        child: Text(
                          label,
                          style: const TextStyle(
                            fontSize: 13,
                            color: DesktopCinemaColors.textSecondary,
                          ),
                        ),
                      ),
                      DesktopKbdChip(keys),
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
