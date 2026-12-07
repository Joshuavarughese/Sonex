import 'package:flutter/material.dart';

import '../../ffi/sonex_bindings.dart';
import '../../state/app_state.dart';

class SetupAudioPage extends StatelessWidget {
  const SetupAudioPage({super.key});

  @override
  Widget build(BuildContext context) {
    final state = AppStateScope.of(context);
    final theme = Theme.of(context);

    return Card(
      child: Padding(
        padding: const EdgeInsets.all(20),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              children: [
                Icon(
                  Icons.tune_outlined,
                  size: 22,
                  color: theme.colorScheme.primary,
                ),
                const SizedBox(width: 10),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        'Step 1: Mode & Audio Devices',
                        style: theme.textTheme.titleMedium?.copyWith(
                          fontWeight: FontWeight.w700,
                        ),
                      ),
                      Text(
                        'Select stream direction, microphone, and output speaker.',
                        style: theme.textTheme.bodySmall?.copyWith(
                          color: theme.colorScheme.onSurfaceVariant,
                        ),
                      ),
                    ],
                  ),
                ),
                IconButton(
                  tooltip: 'Refresh audio devices',
                  icon: const Icon(Icons.refresh),
                  onPressed: state.refreshDevices,
                ),
              ],
            ),
            const SizedBox(height: 20),

            Text(
              'Stream Direction',
              style: theme.textTheme.labelMedium?.copyWith(
                fontWeight: FontWeight.w600,
                color: theme.colorScheme.onSurfaceVariant,
              ),
            ),
            const SizedBox(height: 8),
            SizedBox(
              width: double.infinity,
              child: SegmentedButton<StreamMode>(
                segments: const [
                  ButtonSegment(
                    value: StreamMode.sendOnly,
                    icon: Icon(Icons.mic_outlined, size: 18),
                    label: Text('Send Only'),
                  ),
                  ButtonSegment(
                    value: StreamMode.receiveOnly,
                    icon: Icon(Icons.headphones_outlined, size: 18),
                    label: Text('Receive Only'),
                  ),
                  ButtonSegment(
                    value: StreamMode.duplex,
                    icon: Icon(Icons.swap_horiz, size: 18),
                    label: Text('Bi-Directional'),
                  ),
                ],
                selected: {state.streamMode},
                onSelectionChanged:
                    state.isStreaming
                        ? null
                        : (sel) => state.setStreamMode(sel.first),
              ),
            ),
            const SizedBox(height: 20),

            if (state.streamMode != StreamMode.receiveOnly) ...[
              _DeviceDropdown(
                label: 'Input Source (Microphone)',
                icon: Icons.mic_none_outlined,
                devices: state.inputDevices,
                selectedId: state.selectedInputId,
                enabled: !state.isStreaming,
                onChanged: state.setSelectedInput,
              ),
              const SizedBox(height: 16),
            ],

            if (state.streamMode != StreamMode.sendOnly) ...[
              Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Expanded(
                    child: _DeviceDropdown(
                      label: 'Output Device (Speaker / Headphones)',
                      icon: Icons.volume_up_outlined,
                      devices: state.outputDevices,
                      selectedId: state.selectedOutputId,
                      enabled: !state.isStreaming,
                      onChanged: state.setSelectedOutput,
                    ),
                  ),
                  const SizedBox(width: 10),
                  SizedBox(
                    height: 48,
                    child: OutlinedButton.icon(
                      onPressed:
                          state.isNativeAvailable
                              ? state.testOutputSpeaker
                              : null,
                      icon: const Icon(Icons.play_circle_outline, size: 18),
                      label: const Text('Test'),
                    ),
                  ),
                ],
              ),
              const SizedBox(height: 16),
            ],

            Text(
              'Audio Quality & Packet Size',
              style: theme.textTheme.labelMedium?.copyWith(
                fontWeight: FontWeight.w600,
                color: theme.colorScheme.onSurfaceVariant,
              ),
            ),
            const SizedBox(height: 8),
            Row(
              children: [
                Expanded(
                  child: DropdownButtonFormField<int>(
                    value: state.sampleRate,
                    isExpanded: true,
                    decoration: const InputDecoration(labelText: 'Rate'),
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
                const SizedBox(width: 8),
                Expanded(
                  child: DropdownButtonFormField<int>(
                    value: state.channels,
                    isExpanded: true,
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
                const SizedBox(width: 8),
                Expanded(
                  child: DropdownButtonFormField<int>(
                    value: state.frameDurationMs,
                    isExpanded: true,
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
            const SizedBox(height: 16),

            Text(
              'Codec & Bandwidth Optimization',
              style: theme.textTheme.labelMedium?.copyWith(
                fontWeight: FontWeight.w600,
                color: theme.colorScheme.onSurfaceVariant,
              ),
            ),
            const SizedBox(height: 8),
            SizedBox(
              width: double.infinity,
              child: SegmentedButton<AudioCodecMode>(
                segments: const [
                  ButtonSegment(
                    value: AudioCodecMode.pcmI16,
                    icon: Icon(Icons.waves_outlined, size: 16),
                    label: Text('PCM (Raw)'),
                  ),
                  ButtonSegment(
                    value: AudioCodecMode.opus,
                    icon: Icon(Icons.compress_outlined, size: 16),
                    label: Text('Opus (Low BW)'),
                  ),
                ],
                selected: {state.codecMode},
                onSelectionChanged:
                    state.isStreaming
                        ? null
                        : (sel) => state.setCodecMode(sel.first),
              ),
            ),
            const SizedBox(height: 12),

            Material(
              color: theme.colorScheme.surfaceContainerHighest.withValues(
                alpha: 0.4,
              ),
              borderRadius: BorderRadius.circular(10),
              child: Padding(
                padding: const EdgeInsets.symmetric(
                  horizontal: 12,
                  vertical: 8,
                ),
                child: Column(
                  children: [
                    SwitchListTile(
                      contentPadding: EdgeInsets.zero,
                      dense: true,
                      title: const Text('Silence Suppression (VAD)'),
                      subtitle: Text(
                        state.vadEnabled
                            ? 'Skips silence (${state.vadHangoverMs} ms hangover)'
                            : 'Off — sends continuous audio when unmuted',
                        style: theme.textTheme.labelSmall?.copyWith(
                          color: theme.colorScheme.onSurfaceVariant,
                        ),
                      ),
                      value: state.vadEnabled,
                      onChanged: (v) => state.setVad(enabled: v),
                    ),
                    if (state.vadEnabled) ...[
                      Row(
                        children: [
                          Text(
                            'Sensitivity',
                            style: theme.textTheme.labelSmall?.copyWith(
                              color: theme.colorScheme.onSurfaceVariant,
                            ),
                          ),
                          Expanded(
                            child: Slider(
                              value: state.vadThreshold,
                              min: 0.002,
                              max: 0.08,
                              onChanged: (v) => state.setVad(threshold: v),
                            ),
                          ),
                          Text(
                            state.vadThreshold.toStringAsFixed(3),
                            style: theme.textTheme.labelSmall?.copyWith(
                              fontFeatures: const [
                                FontFeature.tabularFigures(),
                              ],
                            ),
                          ),
                        ],
                      ),
                    ],
                  ],
                ),
              ),
            ),
            const SizedBox(height: 24),

            Row(
              mainAxisAlignment: MainAxisAlignment.end,
              children: [
                FilledButton.icon(
                  onPressed: state.nextStep,
                  icon: const Icon(Icons.arrow_forward),
                  label: const Text('Next: Network Setup'),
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
