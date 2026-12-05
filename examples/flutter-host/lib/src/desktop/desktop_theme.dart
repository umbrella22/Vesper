import 'package:material_ui/material_ui.dart';

/// Shared "Vesper Screening Room" palette constants matching the Rust WGPUI host.
abstract final class DesktopCinemaColors {
  static const Color stageVoid = Color(0xFF090A09);
  static const Color canvasBg = Color(0xFF141514);
  static const Color surfaceRail = Color(0xFF171816);
  static const Color surfaceElevated = Color(0xFF1B1C1A);
  static const Color surfaceHud = Color(0xE6181917);
  static const Color surfaceDrawer = Color(0xF5181917);
  static const Color surfacePopover = Color(0xF21E1F1C);
  static const Color surfaceTooltip = Color(0xFF252622);
  static const Color surfaceSubtle = Color(0xFF222320);
  static const Color surfaceHover = Color(0xFF2B2C28);
  static const Color surfaceActive = Color(0xFF2D2820);

  static const Color borderHairline = Color(0x17F2EEE6);
  static const Color borderHud = Color(0x24F2EEE6);
  static const Color borderStrong = Color(0x36F2EEE6);

  static const Color textPrimary = Color(0xFFF2EEE6);
  static const Color textSecondary = Color(0xFFA7A69F);
  static const Color textMuted = Color(0xFF6E7068);

  static const Color amber = Color(0xFFEDB374);
  static const Color amberHover = Color(0xFFF5C792);
  static const Color amberKnob = Color(0xFFF7D8AE);
  static const Color amberInk = Color(0xFF1E160D);

  static const Color success = Color(0xFF7BC49B);
  static const Color danger = Color(0xFFE07A74);

  static const List<BoxShadow> hudShadows = <BoxShadow>[
    BoxShadow(color: Color(0x7A000000), blurRadius: 32, offset: Offset(0, 12)),
    BoxShadow(color: Color(0x4D000000), blurRadius: 10, offset: Offset(0, 3)),
  ];

  static const List<BoxShadow> popoverShadows = <BoxShadow>[
    BoxShadow(color: Color(0x88000000), blurRadius: 24, offset: Offset(0, 10)),
    BoxShadow(color: Color(0x50000000), blurRadius: 8, offset: Offset(0, 2)),
  ];
}

ThemeData buildDesktopCinemaTheme() {
  const scheme = ColorScheme(
    brightness: Brightness.dark,
    primary: DesktopCinemaColors.amber,
    onPrimary: DesktopCinemaColors.amberInk,
    primaryContainer: DesktopCinemaColors.surfaceActive,
    onPrimaryContainer: DesktopCinemaColors.amber,
    secondary: DesktopCinemaColors.amber,
    onSecondary: DesktopCinemaColors.amberInk,
    secondaryContainer: DesktopCinemaColors.surfaceActive,
    onSecondaryContainer: DesktopCinemaColors.amber,
    tertiary: DesktopCinemaColors.success,
    onTertiary: DesktopCinemaColors.amberInk,
    error: DesktopCinemaColors.danger,
    onError: DesktopCinemaColors.amberInk,
    surface: DesktopCinemaColors.surfaceElevated,
    onSurface: DesktopCinemaColors.textPrimary,
    onSurfaceVariant: DesktopCinemaColors.textSecondary,
    surfaceContainerLowest: DesktopCinemaColors.stageVoid,
    surfaceContainerLow: DesktopCinemaColors.canvasBg,
    surfaceContainer: DesktopCinemaColors.surfaceRail,
    surfaceContainerHigh: DesktopCinemaColors.surfaceElevated,
    surfaceContainerHighest: DesktopCinemaColors.surfaceSubtle,
    outline: DesktopCinemaColors.borderStrong,
    outlineVariant: DesktopCinemaColors.borderHairline,
    inverseSurface: DesktopCinemaColors.textPrimary,
    onInverseSurface: DesktopCinemaColors.canvasBg,
    inversePrimary: DesktopCinemaColors.amberInk,
    shadow: Colors.black,
    scrim: Colors.black,
  );

  final base = ThemeData(
    useMaterial3: true,
    brightness: Brightness.dark,
    colorScheme: scheme,
  );

  return base.copyWith(
    scaffoldBackgroundColor: DesktopCinemaColors.canvasBg,
    dividerColor: DesktopCinemaColors.borderHairline,
    splashColor: DesktopCinemaColors.amber.withValues(alpha: 0.08),
    highlightColor: DesktopCinemaColors.textPrimary.withValues(alpha: 0.06),
    hoverColor: DesktopCinemaColors.surfaceHover.withValues(alpha: 0.72),
    textTheme: base.textTheme.apply(
      bodyColor: DesktopCinemaColors.textPrimary,
      displayColor: DesktopCinemaColors.textPrimary,
    ),
    cardTheme: CardThemeData(
      color: DesktopCinemaColors.surfaceElevated,
      surfaceTintColor: Colors.transparent,
      elevation: 0,
      margin: EdgeInsets.zero,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(14),
        side: const BorderSide(color: DesktopCinemaColors.borderHairline),
      ),
    ),
    dialogTheme: DialogThemeData(
      backgroundColor: DesktopCinemaColors.surfaceElevated,
      surfaceTintColor: Colors.transparent,
      elevation: 16,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(16),
        side: const BorderSide(color: DesktopCinemaColors.borderHud),
      ),
    ),
    popupMenuTheme: PopupMenuThemeData(
      color: DesktopCinemaColors.surfacePopover,
      surfaceTintColor: Colors.transparent,
      elevation: 12,
      shadowColor: const Color(0x99000000),
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(12),
        side: const BorderSide(color: DesktopCinemaColors.borderHud),
      ),
      textStyle: const TextStyle(
        color: DesktopCinemaColors.textPrimary,
        fontSize: 13,
      ),
    ),
    snackBarTheme: SnackBarThemeData(
      behavior: SnackBarBehavior.floating,
      backgroundColor: DesktopCinemaColors.surfacePopover,
      contentTextStyle: const TextStyle(color: DesktopCinemaColors.textPrimary),
      actionTextColor: DesktopCinemaColors.amber,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(12),
        side: const BorderSide(color: DesktopCinemaColors.borderHud),
      ),
    ),
    tooltipTheme: TooltipThemeData(
      waitDuration: const Duration(milliseconds: 450),
      padding: const EdgeInsets.symmetric(horizontal: 9, vertical: 5),
      textStyle: const TextStyle(
        color: DesktopCinemaColors.textPrimary,
        fontSize: 11,
        fontWeight: FontWeight.w500,
      ),
      decoration: BoxDecoration(
        color: DesktopCinemaColors.surfaceTooltip,
        borderRadius: BorderRadius.circular(6),
        border: Border.all(color: DesktopCinemaColors.borderStrong),
        boxShadow: DesktopCinemaColors.popoverShadows,
      ),
    ),
    scrollbarTheme: ScrollbarThemeData(
      thumbColor: WidgetStateProperty.all(
        DesktopCinemaColors.textMuted.withValues(alpha: 0.45),
      ),
      radius: const Radius.circular(999),
      thickness: WidgetStateProperty.all(5),
    ),
    filledButtonTheme: FilledButtonThemeData(
      style: FilledButton.styleFrom(
        backgroundColor: DesktopCinemaColors.amber,
        foregroundColor: DesktopCinemaColors.amberInk,
        disabledBackgroundColor: DesktopCinemaColors.surfaceSubtle,
        disabledForegroundColor: DesktopCinemaColors.textMuted,
        padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 10),
        textStyle: const TextStyle(fontSize: 13, fontWeight: FontWeight.w600),
        shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(10)),
      ),
    ),
    outlinedButtonTheme: OutlinedButtonThemeData(
      style: OutlinedButton.styleFrom(
        foregroundColor: DesktopCinemaColors.textPrimary,
        backgroundColor: DesktopCinemaColors.surfaceSubtle,
        side: const BorderSide(color: DesktopCinemaColors.borderHud),
        padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
        textStyle: const TextStyle(fontSize: 13, fontWeight: FontWeight.w500),
        shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(10)),
      ),
    ),
    textButtonTheme: TextButtonThemeData(
      style: TextButton.styleFrom(
        foregroundColor: DesktopCinemaColors.textSecondary,
        padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
        shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(9)),
      ),
    ),
    inputDecorationTheme: InputDecorationTheme(
      filled: true,
      fillColor: DesktopCinemaColors.surfaceSubtle,
      labelStyle: const TextStyle(color: DesktopCinemaColors.textSecondary),
      hintStyle: const TextStyle(color: DesktopCinemaColors.textMuted),
      contentPadding: const EdgeInsets.symmetric(horizontal: 14, vertical: 12),
      border: OutlineInputBorder(
        borderRadius: BorderRadius.circular(10),
        borderSide: const BorderSide(color: DesktopCinemaColors.borderHairline),
      ),
      enabledBorder: OutlineInputBorder(
        borderRadius: BorderRadius.circular(10),
        borderSide: const BorderSide(color: DesktopCinemaColors.borderHairline),
      ),
      focusedBorder: OutlineInputBorder(
        borderRadius: BorderRadius.circular(10),
        borderSide: const BorderSide(
          color: DesktopCinemaColors.amber,
          width: 1.5,
        ),
      ),
      errorBorder: OutlineInputBorder(
        borderRadius: BorderRadius.circular(10),
        borderSide: const BorderSide(color: DesktopCinemaColors.danger),
      ),
      focusedErrorBorder: OutlineInputBorder(
        borderRadius: BorderRadius.circular(10),
        borderSide: const BorderSide(
          color: DesktopCinemaColors.danger,
          width: 1.5,
        ),
      ),
    ),
  );
}
