import 'package:flutter/material.dart';

class VuMeter extends StatelessWidget {
  const VuMeter({
    super.key,
    required this.label,
    required this.level,
    required this.icon,
    this.muted = false,
  });

  final String label;
  final double level;
  final IconData icon;
  final bool muted;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final clamped = muted ? 0.0 : level.clamp(0.0, 1.0);
    final pct = (clamped * 100).round();

    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Row(
          children: [
            Icon(
              muted ? Icons.mic_off_outlined : icon,
              size: 16,
              color:
                  muted ? theme.colorScheme.error : theme.colorScheme.primary,
            ),
            const SizedBox(width: 6),
            Text(
              label,
              style: theme.textTheme.labelMedium?.copyWith(
                fontWeight: FontWeight.w600,
              ),
            ),
            const Spacer(),
            Text(
              muted ? 'MUTED' : '$pct%',
              style: theme.textTheme.labelSmall?.copyWith(
                fontFeatures: const [FontFeature.tabularFigures()],
                color:
                    muted
                        ? theme.colorScheme.error
                        : theme.colorScheme.onSurfaceVariant,
              ),
            ),
          ],
        ),
        const SizedBox(height: 6),
        ClipRRect(
          borderRadius: BorderRadius.circular(4),
          child: SizedBox(
            height: 8,
            child: LayoutBuilder(
              builder: (context, constraints) {
                final fillWidth = constraints.maxWidth * clamped;
                return Stack(
                  children: [
                    Container(
                      width: constraints.maxWidth,
                      color: theme.colorScheme.surfaceContainerHighest,
                    ),
                    AnimatedContainer(
                      duration: const Duration(milliseconds: 55),
                      width: fillWidth,
                      decoration: const BoxDecoration(
                        gradient: LinearGradient(
                          colors: [
                            Color(0xFF10B981),
                            Color(0xFFF59E0B),
                            Color(0xFFEF4444),
                          ],
                          stops: [0.0, 0.72, 1.0],
                        ),
                      ),
                    ),
                  ],
                );
              },
            ),
          ),
        ),
      ],
    );
  }
}
