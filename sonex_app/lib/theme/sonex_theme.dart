import 'package:flutter/material.dart';

class SonexTheme {
  static const Color _accent = Color(0xFF0EA5E9); // Crisp studio cyan-blue
  static const Color _secondary = Color(0xFF10B981); // Emerald live indicator

  static ThemeData dark() {
    const bg = Color(0xFF0B0F17);
    const surface = Color(0xFF121824);
    const surfaceAlt = Color(0xFF1A2232);
    const border = Color(0xFF253047);

    final scheme = ColorScheme.fromSeed(
      seedColor: _accent,
      brightness: Brightness.dark,
      primary: _accent,
      secondary: _secondary,
      surface: surface,
    );

    return _buildTheme(
      scheme: scheme,
      scaffoldBg: bg,
      cardBg: surface,
      inputBg: surfaceAlt,
      borderColor: border,
    );
  }

  static ThemeData light() {
    const bg = Color(0xFFF3F6FA);
    const surface = Color(0xFFFFFFFF);
    const surfaceAlt = Color(0xFFF1F5F9);
    const border = Color(0xFFE2E8F0);

    final scheme = ColorScheme.fromSeed(
      seedColor: _accent,
      brightness: Brightness.light,
      primary: const Color(0xFF0284C7),
      secondary: const Color(0xFF059669),
      surface: surface,
    );

    return _buildTheme(
      scheme: scheme,
      scaffoldBg: bg,
      cardBg: surface,
      inputBg: surfaceAlt,
      borderColor: border,
    );
  }

  static ThemeData _buildTheme({
    required ColorScheme scheme,
    required Color scaffoldBg,
    required Color cardBg,
    required Color inputBg,
    required Color borderColor,
  }) {
    return ThemeData(
      useMaterial3: true,
      colorScheme: scheme,
      scaffoldBackgroundColor: scaffoldBg,
      cardTheme: CardThemeData(
        color: cardBg,
        elevation: 0,
        margin: EdgeInsets.zero,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(14),
          side: BorderSide(color: borderColor, width: 1),
        ),
      ),
      inputDecorationTheme: InputDecorationTheme(
        filled: true,
        fillColor: inputBg,
        isDense: true,
        contentPadding: const EdgeInsets.symmetric(
          horizontal: 12,
          vertical: 12,
        ),
        border: OutlineInputBorder(
          borderRadius: BorderRadius.circular(10),
          borderSide: BorderSide(color: borderColor),
        ),
        enabledBorder: OutlineInputBorder(
          borderRadius: BorderRadius.circular(10),
          borderSide: BorderSide(color: borderColor),
        ),
        focusedBorder: OutlineInputBorder(
          borderRadius: BorderRadius.circular(10),
          borderSide: BorderSide(color: scheme.primary, width: 1.5),
        ),
      ),
      dividerTheme: DividerThemeData(color: borderColor, thickness: 1),
      sliderTheme: SliderThemeData(
        trackHeight: 4,
        thumbShape: const RoundSliderThumbShape(enabledThumbRadius: 7),
        overlayShape: const RoundSliderOverlayShape(overlayRadius: 14),
      ),
    );
  }
}
