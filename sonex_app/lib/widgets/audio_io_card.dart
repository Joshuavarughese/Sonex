import 'package:flutter/material.dart';

import '../ffi/sonex_bindings.dart';
import '../state/app_state.dart';
import 'vu_meter.dart';

class AudioIoCard extends StatelessWidget {
  const AudioIoCard({super.key});

  @override
  Widget build(BuildContext context) {
    final state = AppStateScope.of(context);
    final theme = Theme.of(context);
    final stats = state.stats;

    return Card(
      child: Padding(
        padding: const EdgeInsets.all(18),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              children: [
                Icon(
                  Icons.tune_outlined,
                  size: 20,
                  color: theme.colorScheme.primary,
                ),
                const SizedBox(width: 8),
                Text(
                  'Audio I/O & Levels',
                  style: theme.textTheme.titleMedium?.copyWith(
                    fontWeight: FontWeight.w600,
                  ),
                ),
                const Spacer(),
                IconButton(
                  tooltip: 'Refresh audio devices',
                  icon: const Icon(Icons.refresh, size: 18),
                  onPressed: state.refreshDevices,
                ),
              ],
            ),
            const SizedBox(height: 12),

            // Input device + meter + gain
            _DeviceDropdown(
              label: 'Input Source',
              icon: Icons.mic_none_outlined,
              devices: state.inputDevices,
              selectedId: state.selectedInputId,
              enabled: !state.isStreaming,
              onChanged: state.setSelectedInput,
            ),
            const SizedBox(height: 10),
            VuMeter(
              label: 'Input Level',
              level: stats.inputPeak,
              icon: Icons.mic_none_outlined,
              muted: state.muted,
            ),
            _GainSlider(
              label: 'Input Gain',
              value: state.inputGain,
              onChanged: state.setInputGain,
            ),

            const Divider(height: 20),

            // Output device + meter + gain
            _DeviceDropdown(
              label: 'Output Device',
              icon: Icons.volume_up_outlined,
              devices: state.outputDevices,
              selectedId: state.selectedOutputId,
              enabled: !state.isStreaming,
              onChanged: state.setSelectedOutput,
            ),
            const SizedBox(height: 10),
            VuMeter(
              label: 'Output Level',
              level: stats.outputPeak,
              icon: Icons.volume_up_outlined,
            ),
            _GainSlider(
              label: 'Output Gain',
              value: state.outputGain,
              onChanged: state.setOutputGain,
            ),

            const Divider(height: 20),

            // Audio format row
            Row(
              children: [
                Expanded(
                  child: DropdownButtonFormField<int>(
                    value: state.sampleRate,
                    decoration: const InputDecoration(labelText: 'Sample Rate'),
                    items: const [
                      DropdownMenuItem(value: 16000, child: Text('16 kHz')),
                      DropdownMenuItem(value: 44100, child: Text('44.1 kHz')),
                      DropdownMenuItem(value: 48000, child: Text('48 kHz')),
                    ],
                    onChanged:
                        state.isStreaming
                            ? null
                            : (v) => state.setAudioFormat(sampleRate: v),
                  ),
                ),
                const SizedBox(width: 10),
                Expanded(
                  child: DropdownButtonFormField<int>(
                    value: state.channels,
                    decoration: const InputDecoration(labelText: 'Channels'),
                    items: const [
                      DropdownMenuItem(value: 1, child: Text('Mono')),
                      DropdownMenuItem(value: 2, child: Text('Stereo')),
                    ],
                    onChanged:
                        state.isStreaming
                            ? null
                            : (v) => state.setAudioFormat(channels: v),
                  ),
                ),
                const SizedBox(width: 10),
                Expanded(
                  child: DropdownButtonFormField<int>(
                    value: state.frameDurationMs,
                    decoration: const InputDecoration(labelText: 'Frame'),
                    items: const [
                      DropdownMenuItem(value: 5, child: Text('5 ms')),
                      DropdownMenuItem(value: 10, child: Text('10 ms')),
                      DropdownMenuItem(value: 20, child: Text('20 ms')),
                    ],
                    onChanged:
                        state.isStreaming
                            ? null
                            : (v) => state.setAudioFormat(frameDurationMs: v),
                  ),
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}

class _DeviceDropdown extends StatelessWidget {
  const _DeviceDropdown({
    required this.label,
    required this.icon,
    required this.devices,
    required this.selectedId,
    required this.enabled,
    required this.onChanged,
  });

  final String label;
  final IconData icon;
  final List<AudioDeviceItem> devices;
  final int selectedId;
  final bool enabled;
  final ValueChanged<int> onChanged;

  @override
  Widget build(BuildContext context) {
    final validSelection =
        selectedId == -1 || devices.any((d) => d.id == selectedId)
            ? selectedId
            : -1;

    return DropdownButtonFormField<int>(
      value: validSelection,
      isExpanded: true,
      decoration: InputDecoration(
        labelText: label,
        prefixIcon: Icon(icon, size: 18),
      ),
      items: [
        const DropdownMenuItem(value: -1, child: Text('System Default')),
        ...devices.map(
          (d) => DropdownMenuItem(
            value: d.id,
            child: Text(
              d.isDefault ? '${d.name} (Default)' : d.name,
              overflow: TextOverflow.ellipsis,
            ),
          ),
        ),
      ],
      onChanged: enabled ? (v) => onChanged(v ?? -1) : null,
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
