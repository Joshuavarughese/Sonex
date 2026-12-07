import 'package:flutter/material.dart';

import '../../state/app_state.dart';
import '../../widgets/telemetry_card.dart';
import '../../widgets/vu_meter.dart';

class LiveSessionPage extends StatelessWidget {
  const LiveSessionPage({super.key});

  @override
  Widget build(BuildContext context) {
    final state = AppStateScope.of(context);
    final theme = Theme.of(context);
    final stats = state.stats;

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        // Audio Volume Levels & Gain Controls
        Card(
          child: Padding(
            padding: const EdgeInsets.all(20),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Row(
                  children: [
                    Icon(
                      Icons.graphic_eq,
                      size: 22,
                      color: theme.colorScheme.primary,
                    ),
                    const SizedBox(width: 10),
                    Text(
                      'Volume Levels & Controls',
                      style: theme.textTheme.titleMedium?.copyWith(
                        fontWeight: FontWeight.w700,
                      ),
                    ),
                    const Spacer(),
                    Text(
                      state.streamMode.label,
                      style: theme.textTheme.labelMedium?.copyWith(
                        color: theme.colorScheme.onSurfaceVariant,
                      ),
                    ),
                  ],
                ),
                const SizedBox(height: 18),

                VuMeter(
                  label: 'Input Level (Mic)',
                  level: stats.inputPeak,
                  icon: Icons.mic_none_outlined,
                  muted: state.muted,
                ),
                _GainSlider(
                  label: 'Input Gain',
                  value: state.inputGain,
                  onChanged: state.setInputGain,
                ),
                const SizedBox(height: 12),

                VuMeter(
                  label: 'Output Level (Speaker)',
                  level: stats.outputPeak,
                  icon: Icons.volume_up_outlined,
                ),
                _GainSlider(
                  label: 'Output Gain',
                  value: state.outputGain,
                  onChanged: state.setOutputGain,
                ),
                if (state.streamMode != StreamMode.receiveOnly) ...[
                  const SizedBox(height: 4),
                  SwitchListTile(
                    contentPadding: EdgeInsets.zero,
                    dense: true,
                    secondary: const Icon(Icons.graphic_eq, size: 18),
                    title: const Text('Silence Suppression (VAD)'),
                    subtitle: Text(
                      state.vadEnabled
                          ? 'Active (${state.vadHangoverMs} ms hangover)'
                          : 'Off (Mute still pauses packets)',
                      style: theme.textTheme.labelSmall?.copyWith(
                        color: theme.colorScheme.onSurfaceVariant,
                      ),
                    ),
                    value: state.vadEnabled,
                    onChanged: (v) => state.setVad(enabled: v),
                  ),
                ],
                const SizedBox(height: 16),

                Row(
                  children: [
                    OutlinedButton.icon(
                      style: OutlinedButton.styleFrom(
                        padding: const EdgeInsets.symmetric(
                          horizontal: 16,
                          vertical: 14,
                        ),
                        foregroundColor:
                            state.muted ? theme.colorScheme.error : null,
                      ),
                      onPressed:
                          state.streamMode == StreamMode.receiveOnly
                              ? null
                              : state.toggleMuted,
                      icon: Icon(
                        state.muted
                            ? Icons.mic_off_outlined
                            : Icons.mic_outlined,
                      ),
                      label: Text(state.muted ? 'Unmute Mic' : 'Mute Mic'),
                    ),
                    const SizedBox(width: 12),
                    Expanded(
                      child:
                          state.isStreaming
                              ? FilledButton.icon(
                                style: FilledButton.styleFrom(
                                  padding: const EdgeInsets.symmetric(
                                    vertical: 14,
                                  ),
                                  backgroundColor: theme.colorScheme.error,
                                ),
                                onPressed: state.stopStream,
                                icon: const Icon(Icons.stop_circle_outlined),
                                label: const Text('Stop Stream'),
                              )
                              : FilledButton.icon(
                                style: FilledButton.styleFrom(
                                  padding: const EdgeInsets.symmetric(
                                    vertical: 14,
                                  ),
                                ),
                                onPressed: () => state.setStep(0),
                                icon: const Icon(Icons.settings_outlined),
                                label: const Text('Back to Setup'),
                              ),
                    ),
                  ],
                ),
              ],
            ),
          ),
        ),
        const SizedBox(height: 16),

        // Full Telemetry Card (Ping, Latency, Packets, Bytes, Jitter, Latched Peer)
        const TelemetryCard(),
      ],
    );
  }
}

class _GainSlider extends StatelessWidget {
  const _GainSlider({
    required this.label,
    required this.value,
    required this.onChanged,
  });

  final String label;
  final double value;
  final ValueChanged<double> onChanged;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    return Row(
      children: [
        SizedBox(
          width: 82,
          child: Text(
            label,
            style: theme.textTheme.labelSmall?.copyWith(
              color: theme.colorScheme.onSurfaceVariant,
            ),
          ),
        ),
        Expanded(
          child: Slider(
            value: value,
            min: 0.0,
            max: 2.0,
            divisions: 40,
            onChanged: onChanged,
          ),
        ),
        SizedBox(
          width: 44,
          child: Text(
            '${(value * 100).round()}%',
            textAlign: TextAlign.end,
            style: theme.textTheme.labelSmall?.copyWith(
              fontFeatures: const [FontFeature.tabularFigures()],
            ),
          ),
        ),
      ],
    );
  }
}
