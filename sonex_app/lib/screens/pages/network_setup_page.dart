import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../../state/app_state.dart';

class NetworkSetupPage extends StatefulWidget {
  const NetworkSetupPage({super.key});

  @override
  State<NetworkSetupPage> createState() => _NetworkSetupPageState();
}

class _NetworkSetupPageState extends State<NetworkSetupPage> {
  late final TextEditingController _bindCtrl;
  bool _initialized = false;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (!_initialized) {
      _bindCtrl = TextEditingController(text: AppStateScope.of(context).bindAddr);
      _initialized = true;
    }
  }

  @override
  void dispose() {
    _bindCtrl.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final state = AppStateScope.of(context);
    final theme = Theme.of(context);
    final probe = state.natProbe;

    return Card(
      child: Padding(
        padding: const EdgeInsets.all(20),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              children: [
                Icon(
                  Icons.public_outlined,
                  size: 22,
                  color: theme.colorScheme.primary,
                ),
                const SizedBox(width: 10),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        'Step 2: Network & Discovery',
                        style: theme.textTheme.titleMedium?.copyWith(
                          fontWeight: FontWeight.w700,
                        ),
                      ),
                      Text(
                        'Choose whether both devices share Wi-Fi or connect over the internet.',
                        style: theme.textTheme.bodySmall?.copyWith(
                          color: theme.colorScheme.onSurfaceVariant,
                        ),
                      ),
                    ],
                  ),
                ),
              ],
            ),
            const SizedBox(height: 20),

            SizedBox(
              width: double.infinity,
              child: SegmentedButton<bool>(
                segments: const [
                  ButtonSegment(
                    value: true,
                    icon: Icon(Icons.wifi, size: 18),
                    label: Text('Same Wi-Fi / LAN'),
                  ),
                  ButtonSegment(
                    value: false,
                    icon: Icon(Icons.cell_tower, size: 18),
                    label: Text('Internet / Mobile Data'),
                  ),
                ],
                selected: {state.isLocalNetwork},
                onSelectionChanged: (sel) => state.setIsLocalNetwork(sel.first),
              ),
            ),
            const SizedBox(height: 18),

            TextField(
              controller: _bindCtrl,
              enabled: !state.isStreaming,
              onChanged: state.setBindAddr,
              decoration: const InputDecoration(
                labelText: 'Local UDP Bind Address',
                hintText: '0.0.0.0:50000',
                prefixIcon: Icon(Icons.lan_outlined, size: 18),
                helperText: 'Keep 0.0.0.0:50000 unless the port is in use.',
              ),
            ),
            const SizedBox(height: 18),

            if (state.isLocalNetwork)
              _LocalIpCard(
                endpoints: state.localLanEndpoints,
                onRefresh: state.refreshLocalIps,
              )
            else ...[
              Container(
                padding: const EdgeInsets.all(14),
                decoration: BoxDecoration(
                  color: theme.colorScheme.surfaceContainerHighest.withValues(
                    alpha: 0.45,
                  ),
                  borderRadius: BorderRadius.circular(12),
                ),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Row(
                      children: [
                        Icon(
                          Icons.radar_outlined,
                          size: 18,
                          color: theme.colorScheme.primary,
                        ),
                        const SizedBox(width: 8),
                        Text(
                          'Public Address (Google & Cloudflare STUN)',
                          style: theme.textTheme.labelLarge?.copyWith(
                            fontWeight: FontWeight.w600,
                          ),
                        ),
                      ],
                    ),
                    const SizedBox(height: 10),
                    Row(
                      children: [
                        Expanded(
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Text(
                                probe != null
                                    ? probe.publicAddr
                                    : 'Tap Discover to find your public IP:Port',
                                style: theme.textTheme.bodyMedium?.copyWith(
                                  fontWeight: FontWeight.w600,
                                  fontFeatures: const [
                                    FontFeature.tabularFigures(),
                                  ],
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
                            icon: const Icon(Icons.content_copy_outlined),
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
                        FilledButton.tonalIcon(
                          onPressed:
                              state.isProbingStun ? null : state.probeStun,
                          icon:
                              state.isProbingStun
                                  ? const SizedBox(
                                    width: 16,
                                    height: 16,
                                    child: CircularProgressIndicator(
                                      strokeWidth: 2,
                                    ),
                                  )
                                  : const Icon(Icons.search, size: 18),
                          label: const Text('Discover'),
                        ),
                      ],
                    ),
                  ],
                ),
              ),
            ],
            const SizedBox(height: 24),

            Row(
              children: [
                OutlinedButton.icon(
                  onPressed: state.prevStep,
                  icon: const Icon(Icons.arrow_back),
                  label: const Text('Back'),
                ),
                const Spacer(),
                FilledButton.icon(
                  onPressed: state.nextStep,
                  icon: const Icon(Icons.arrow_forward),
                  label: const Text('Next: Connect Peer'),
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}

class _LocalIpCard extends StatelessWidget {
  const _LocalIpCard({
    required this.endpoints,
    required this.onRefresh,
  });

  final List<String> endpoints;
  final VoidCallback onRefresh;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    return Container(
      padding: const EdgeInsets.all(14),
      decoration: BoxDecoration(
        color: theme.colorScheme.surfaceContainerHighest.withValues(alpha: 0.45),
        borderRadius: BorderRadius.circular(12),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Icon(Icons.wifi, size: 18, color: theme.colorScheme.primary),
              const SizedBox(width: 8),
              Expanded(
                child: Text(
                  'This Device\'s Wi-Fi / LAN Address',
                  style: theme.textTheme.labelLarge?.copyWith(
                    fontWeight: FontWeight.w600,
                  ),
                ),
              ),
              IconButton(
                tooltip: 'Refresh IP',
                icon: const Icon(Icons.refresh, size: 18),
                onPressed: onRefresh,
              ),
            ],
          ),
          const SizedBox(height: 6),
          if (endpoints.isEmpty)
            Text(
              'No active Wi-Fi / LAN IPv4 address found.',
              style: theme.textTheme.bodySmall?.copyWith(
                color: theme.colorScheme.onSurfaceVariant,
              ),
            )
          else
            ...endpoints.map(
              (ep) => Padding(
                padding: const EdgeInsets.only(top: 4),
                child: Row(
                  children: [
                    Expanded(
                      child: SelectableText(
                        ep,
                        style: theme.textTheme.titleSmall?.copyWith(
                          fontWeight: FontWeight.w700,
                          fontFeatures: const [FontFeature.tabularFigures()],
                        ),
                      ),
                    ),
                    IconButton(
                      tooltip: 'Copy address',
                      icon: const Icon(Icons.content_copy_outlined, size: 16),
                      onPressed: () {
                        Clipboard.setData(ClipboardData(text: ep));
                        ScaffoldMessenger.of(context).showSnackBar(
                          SnackBar(
                            content: Text('Copied $ep'),
                            duration: const Duration(seconds: 1),
                          ),
                        );
                      },
                    ),
                  ],
                ),
              ),
            ),
          const SizedBox(height: 4),
          Text(
            'Share this address so the other device on the same Wi-Fi can connect to you.',
            style: theme.textTheme.bodySmall?.copyWith(
              color: theme.colorScheme.onSurfaceVariant,
            ),
          ),
        ],
      ),
    );
  }
}
