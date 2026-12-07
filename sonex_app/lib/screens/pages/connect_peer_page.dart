import 'package:flutter/material.dart';

import '../../state/app_state.dart';

class ConnectPeerPage extends StatefulWidget {
  const ConnectPeerPage({super.key});

  @override
  State<ConnectPeerPage> createState() => _ConnectPeerPageState();
}

class _ConnectPeerPageState extends State<ConnectPeerPage> {
  late final TextEditingController _peerCtrl;
  bool _initialized = false;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (!_initialized) {
      _peerCtrl = TextEditingController(text: AppStateScope.of(context).peerAddr);
      _initialized = true;
    }
  }

  @override
  void dispose() {
    _peerCtrl.dispose();
    super.dispose();
  }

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
                  Icons.hub_outlined,
                  size: 22,
                  color: theme.colorScheme.primary,
                ),
                const SizedBox(width: 10),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        'Step 3: Connect to Peer',
                        style: theme.textTheme.titleMedium?.copyWith(
                          fontWeight: FontWeight.w700,
                        ),
                      ),
                      Text(
                        'Enter the remote peer address and start live audio streaming.',
                        style: theme.textTheme.bodySmall?.copyWith(
                          color: theme.colorScheme.onSurfaceVariant,
                        ),
                      ),
                    ],
                  ),
                ),
              ],
            ),
            const SizedBox(height: 18),

            // Summary strip
            Wrap(
              spacing: 8,
              runSpacing: 8,
              children: [
                _SummaryChip(
                  icon: Icons.swap_horiz,
                  label: state.streamMode.label,
                ),
                _SummaryChip(
                  icon: state.isLocalNetwork ? Icons.wifi : Icons.cell_tower,
                  label:
                      state.isLocalNetwork ? 'Same Wi-Fi' : 'Internet / Mobile',
                ),
                _SummaryChip(
                  icon: Icons.lan_outlined,
                  label: state.bindAddr,
                ),
                if (state.isLocalNetwork && state.localLanEndpoints.isNotEmpty)
                  _SummaryChip(
                    icon: Icons.devices_outlined,
                    label: 'You: ${state.localLanEndpoints.first}',
                  ),
                if (!state.isLocalNetwork && state.natProbe != null)
                  _SummaryChip(
                    icon: Icons.public_outlined,
                    label: 'You: ${state.natProbe!.publicAddr}',
                  ),
              ],
            ),
            const SizedBox(height: 18),

            TextField(
              controller: _peerCtrl,
              onChanged: state.setPeerAddr,
              decoration: InputDecoration(
                labelText: 'Peer Address (IP:Port)',
                hintText:
                    state.isLocalNetwork
                        ? '192.168.1.109:50000'
                        : '59.88.171.174:50000',
                prefixIcon: const Icon(Icons.podcasts_outlined, size: 18),
                helperText:
                    state.streamMode == StreamMode.receiveOnly &&
                            state.isLocalNetwork
                        ? 'Optional on LAN Receive-Only: leave blank to auto-detect sender.'
                        : 'Required: enter the other device\'s IP and port.',
              ),
            ),
            const SizedBox(height: 16),

            if (!state.isLocalNetwork) ...[
              Container(
                padding: const EdgeInsets.all(12),
                decoration: BoxDecoration(
                  color: theme.colorScheme.surfaceContainerHighest.withValues(
                    alpha: 0.45,
                  ),
                  borderRadius: BorderRadius.circular(10),
                ),
                child: Row(
                  children: [
                    Icon(
                      Icons.bolt_outlined,
                      size: 18,
                      color: theme.colorScheme.primary,
                    ),
                    const SizedBox(width: 10),
                    Expanded(
                      child: Text(
                        'Over internet/mobile data, click Hole Punch on both devices before starting.',
                        style: theme.textTheme.bodySmall?.copyWith(
                          color: theme.colorScheme.onSurfaceVariant,
                        ),
                      ),
                    ),
                    const SizedBox(width: 8),
                    OutlinedButton.icon(
                      onPressed: state.sendPunch,
                      icon: const Icon(Icons.bolt_outlined, size: 16),
                      label: const Text('Hole Punch'),
                    ),
                  ],
                ),
              ),
              const SizedBox(height: 16),
            ],

            Row(
              children: [
                OutlinedButton.icon(
                  onPressed: state.prevStep,
                  icon: const Icon(Icons.arrow_back),
                  label: const Text('Back'),
                ),
                const SizedBox(width: 12),
                Expanded(
                  child: FilledButton.icon(
                    style: FilledButton.styleFrom(
                      padding: const EdgeInsets.symmetric(vertical: 14),
                    ),
                    onPressed:
                        state.isNativeAvailable
                            ? () => state.startStream()
                            : null,
                    icon: const Icon(Icons.play_arrow_rounded),
                    label: const Text('Start Live Stream'),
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

class _SummaryChip extends StatelessWidget {
  const _SummaryChip({required this.icon, required this.label});

  final IconData icon;
  final String label;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 6),
      decoration: BoxDecoration(
        color: theme.colorScheme.surfaceContainerHighest.withValues(alpha: 0.5),
        borderRadius: BorderRadius.circular(8),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Icon(icon, size: 14, color: theme.colorScheme.primary),
          const SizedBox(width: 6),
          Text(
            label,
            style: theme.textTheme.labelSmall?.copyWith(
              fontFeatures: const [FontFeature.tabularFigures()],
            ),
          ),
        ],
      ),
    );
  }
}
