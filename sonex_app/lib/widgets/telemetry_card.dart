import 'package:flutter/material.dart';

import '../state/app_state.dart';

class TelemetryCard extends StatelessWidget {
  const TelemetryCard({super.key});

  @override
  Widget build(BuildContext context) {
    final state = AppStateScope.of(context);
    final theme = Theme.of(context);
    final s = state.stats;

    final pingText =
        s.pingMs >= 0 ? '${s.pingMs.toStringAsFixed(1)} ms' : '--';
    final latencyText =
        state.isStreaming
            ? '${s.estimatedLatencyMs.toStringAsFixed(1)} ms'
            : '--';

    return Card(
      child: Padding(
        padding: const EdgeInsets.all(18),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              children: [
                Icon(
                  Icons.analytics_outlined,
                  size: 20,
                  color: theme.colorScheme.primary,
                ),
                const SizedBox(width: 8),
                Text(
                  'Live Telemetry',
                  style: theme.textTheme.titleMedium?.copyWith(
                    fontWeight: FontWeight.w600,
                  ),
                ),
                const Spacer(),
                if (state.latchedPeerAddr.isNotEmpty)
                  Row(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      Icon(
                        Icons.link,
                        size: 14,
                        color: theme.colorScheme.secondary,
                      ),
                      const SizedBox(width: 4),
                      Text(
                        state.latchedPeerAddr,
                        style: theme.textTheme.labelSmall?.copyWith(
                          fontFeatures: const [FontFeature.tabularFigures()],
                          color: theme.colorScheme.secondary,
                        ),
                      ),
                    ],
                  ),
              ],
            ),
            const SizedBox(height: 14),
            LayoutBuilder(
              builder: (context, constraints) {
                final columns = constraints.maxWidth >= 520 ? 3 : 2;
                const spacing = 10.0;
                final tileWidth =
                    (constraints.maxWidth - spacing * (columns - 1)) / columns;

                return Wrap(
                  spacing: spacing,
                  runSpacing: spacing,
                  children: [
                    _MetricTile(
                      width: tileWidth,
                      icon: Icons.speed_outlined,
                      label: 'Ping (RTT)',
                      value: pingText,
                    ),
                    _MetricTile(
                      width: tileWidth,
                      icon: Icons.timer_outlined,
                      label: 'Est. Latency',
                      value: latencyText,
                    ),
                    _MetricTile(
                      width: tileWidth,
                      icon: Icons.graphic_eq_outlined,
                      label: 'Jitter Queue',
                      value: '${s.jitterDepthFrames} frames',
                    ),
                    _MetricTile(
                      width: tileWidth,
                      icon: Icons.upload_outlined,
                      label: 'Sent',
                      value:
                          '${s.packetsSent} (${_formatBytes(s.bytesSent)})',
                    ),
                    _MetricTile(
                      width: tileWidth,
                      icon: Icons.download_outlined,
                      label: 'Received',
                      value:
                          '${s.packetsReceived} (${_formatBytes(s.bytesReceived)})',
                    ),
                    _MetricTile(
                      width: tileWidth,
                      icon: Icons.warning_amber_outlined,
                      label: 'Lost / Late',
                      value: '${s.lostFrames} / ${s.droppedLate}',
                    ),
                  ],
                );
              },
            ),
          ],
        ),
      ),
    );
  }

  static String _formatBytes(int bytes) {
    if (bytes < 1024) return '$bytes B';
    if (bytes < 1024 * 1024) {
      return '${(bytes / 1024).toStringAsFixed(1)} KB';
    }
    return '${(bytes / (1024 * 1024)).toStringAsFixed(2)} MB';
  }
}

class _MetricTile extends StatelessWidget {
  const _MetricTile({
    required this.width,
    required this.icon,
    required this.label,
    required this.value,
  });

  final double width;
  final IconData icon;
  final String label;
  final String value;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    return Container(
      width: width,
      padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
      decoration: BoxDecoration(
        color: theme.colorScheme.surfaceContainerHighest.withValues(
          alpha: 0.4,
        ),
        borderRadius: BorderRadius.circular(10),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Icon(icon, size: 14, color: theme.colorScheme.onSurfaceVariant),
              const SizedBox(width: 5),
              Expanded(
                child: Text(
                  label,
                  overflow: TextOverflow.ellipsis,
                  style: theme.textTheme.labelSmall?.copyWith(
                    color: theme.colorScheme.onSurfaceVariant,
                  ),
                ),
              ),
            ],
          ),
          const SizedBox(height: 6),
          Text(
            value,
            overflow: TextOverflow.ellipsis,
            style: theme.textTheme.titleSmall?.copyWith(
              fontWeight: FontWeight.w600,
              fontFeatures: const [FontFeature.tabularFigures()],
            ),
          ),
        ],
      ),
    );
  }
}
