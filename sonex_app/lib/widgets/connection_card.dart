import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../state/app_state.dart';

class ConnectionCard extends StatefulWidget {
  const ConnectionCard({super.key});

  @override
  State<ConnectionCard> createState() => _ConnectionCardState();
}

class _ConnectionCardState extends State<ConnectionCard> {
  late final TextEditingController _bindCtrl;
  late final TextEditingController _peerCtrl;
  bool _initialized = false;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (!_initialized) {
      final state = AppStateScope.of(context);
      _bindCtrl = TextEditingController(text: state.bindAddr);
      _peerCtrl = TextEditingController(text: state.peerAddr);
      _initialized = true;
    }
  }

  @override
  void dispose() {
    _bindCtrl.dispose();
    _peerCtrl.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final state = AppStateScope.of(context);
    final theme = Theme.of(context);
    final probe = state.natProbe;

    return Card(
      child: Padding(
        padding: const EdgeInsets.all(18),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              children: [
                Icon(
                  Icons.hub_outlined,
                  size: 20,
                  color: theme.colorScheme.primary,
                ),
                const SizedBox(width: 8),
                Text(
                  'P2P Connection',
                  style: theme.textTheme.titleMedium?.copyWith(
                    fontWeight: FontWeight.w600,
                  ),
                ),
                const Spacer(),
                if (state.localAddr.isNotEmpty)
                  Text(
                    state.localAddr,
                    style: theme.textTheme.labelSmall?.copyWith(
                      fontFeatures: const [FontFeature.tabularFigures()],
                      color: theme.colorScheme.onSurfaceVariant,
                    ),
                  ),
              ],
            ),
            const SizedBox(height: 16),

            Text(
              'Stream Direction',
              style: theme.textTheme.labelMedium?.copyWith(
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
                    icon: Icon(Icons.mic_outlined, size: 16),
                    label: Text('Send'),
                  ),
                  ButtonSegment(
                    value: StreamMode.receiveOnly,
                    icon: Icon(Icons.headphones_outlined, size: 16),
                    label: Text('Receive'),
                  ),
                  ButtonSegment(
                    value: StreamMode.duplex,
                    icon: Icon(Icons.swap_horiz, size: 16),
                    label: Text('Duplex'),
                  ),
                ],
                selected: {state.streamMode},
                onSelectionChanged:
                    state.isStreaming
                        ? null
                        : (sel) => state.setStreamMode(sel.first),
              ),
            ),
            const SizedBox(height: 16),

            Row(
              children: [
                Expanded(
                  flex: 2,
                  child: TextField(
                    controller: _bindCtrl,
                    enabled: !state.isStreaming,
                    onChanged: state.setBindAddr,
                    decoration: const InputDecoration(
                      labelText: 'Local Bind',
                      hintText: '0.0.0.0:50000',
                      prefixIcon: Icon(Icons.lan_outlined, size: 18),
                    ),
                  ),
                ),
                const SizedBox(width: 12),
                Expanded(
                  flex: 3,
                  child: TextField(
                    controller: _peerCtrl,
                    onChanged: state.setPeerAddr,
                    decoration: const InputDecoration(
                      labelText: 'Peer Address (IP:Port)',
                      hintText: '192.168.1.100:50000',
                      prefixIcon: Icon(Icons.podcasts_outlined, size: 18),
                    ),
                  ),
                ),
              ],
            ),
            const SizedBox(height: 14),

            // STUN / NAT panel
            Container(
              padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
              decoration: BoxDecoration(
                color: theme.colorScheme.surfaceContainerHighest.withValues(
                  alpha: 0.45,
                ),
                borderRadius: BorderRadius.circular(10),
              ),
              child: Row(
                children: [
                  Icon(
                    Icons.public_outlined,
                    size: 18,
                    color: theme.colorScheme.primary,
                  ),
                  const SizedBox(width: 10),
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          probe != null
                              ? probe.publicAddr
                              : 'Public STUN address not probed',
                          style: theme.textTheme.bodySmall?.copyWith(
                            fontWeight: FontWeight.w600,
                            fontFeatures: const [FontFeature.tabularFigures()],
                          ),
                        ),
                        if (probe != null)
                          Text(
                            probe.natType == 'cone'
                                ? 'Cone NAT (Direct P2P ready)'
                                : probe.natType == 'symmetric'
                                ? 'Symmetric NAT (stride ${probe.stride >= 0 ? '+${probe.stride}' : probe.stride})'
                                : 'NAT type unknown',
                            style: theme.textTheme.labelSmall?.copyWith(
                              color: theme.colorScheme.onSurfaceVariant,
                            ),
                          ),
                      ],
                    ),
                  ),
                  if (probe != null)
                    IconButton(
                      tooltip: 'Copy public address',
                      icon: const Icon(Icons.content_copy_outlined, size: 16),
                      onPressed: () {
                        Clipboard.setData(
                          ClipboardData(text: probe.publicAddr),
                        );
                        ScaffoldMessenger.of(context).showSnackBar(
                          const SnackBar(
                            content: Text('Public address copied'),
                            duration: Duration(seconds: 1),
                          ),
                        );
                      },
                    ),
                  TextButton.icon(
                    onPressed:
                        state.isProbingStun ? null : () => state.probeStun(),
                    icon:
                        state.isProbingStun
                            ? const SizedBox(
                              width: 14,
                              height: 14,
                              child: CircularProgressIndicator(strokeWidth: 2),
                            )
                            : const Icon(Icons.radar_outlined, size: 16),
                    label: const Text('STUN'),
                  ),
                  const SizedBox(width: 4),
                  OutlinedButton.icon(
                    onPressed: state.sendPunch,
                    icon: const Icon(Icons.bolt_outlined, size: 16),
                    label: const Text('Punch'),
                  ),
                ],
              ),
            ),
            const SizedBox(height: 16),

            Row(
              children: [
                Expanded(
                  child: FilledButton.icon(
                    style: FilledButton.styleFrom(
                      padding: const EdgeInsets.symmetric(vertical: 14),
                      backgroundColor:
                          state.isStreaming
                              ? theme.colorScheme.error
                              : theme.colorScheme.primary,
                    ),
                    onPressed:
                        state.isNativeAvailable
                            ? () {
                              if (state.isStreaming) {
                                state.stopStream();
                              } else {
                                state.startStream();
                              }
                            }
                            : null,
                    icon: Icon(
                      state.isStreaming
                          ? Icons.stop_circle_outlined
                          : Icons.play_arrow_rounded,
                    ),
                    label: Text(
                      state.isStreaming ? 'Stop Stream' : 'Start Stream',
                    ),
                  ),
                ),
                const SizedBox(width: 12),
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
                    state.muted ? Icons.mic_off_outlined : Icons.mic_outlined,
                  ),
                  label: Text(state.muted ? 'Unmute' : 'Mute'),
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}
