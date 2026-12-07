import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../state/app_state.dart';
import 'pages/connect_peer_page.dart';
import 'pages/live_session_page.dart';
import 'pages/network_setup_page.dart';
import 'pages/setup_audio_page.dart';

class HomeScreen extends StatelessWidget {
  const HomeScreen({super.key});

  @override
  Widget build(BuildContext context) {
    final state = AppStateScope.of(context);
    final isDark = state.themeMode == ThemeMode.dark;

    return Scaffold(
      appBar: AppBar(
        elevation: 0,
        scrolledUnderElevation: 0,
        title: Row(
          children: [
            ClipRRect(
              borderRadius: BorderRadius.circular(7),
              child: Image.asset(
                'assets/sonex_logo.png',
                width: 28,
                height: 28,
                fit: BoxFit.cover,
              ),
            ),
            const SizedBox(width: 10),
            const Text(
              'Sonex',
              style: TextStyle(fontWeight: FontWeight.w700, letterSpacing: 0.4),
            ),
            const SizedBox(width: 12),
            _StatusBadge(isStreaming: state.isStreaming),
          ],
        ),
        actions: [
          IconButton(
            tooltip: isDark ? 'Switch to light theme' : 'Switch to dark theme',
            icon: Icon(
              isDark ? Icons.light_mode_outlined : Icons.dark_mode_outlined,
            ),
            onPressed: state.toggleTheme,
          ),
          const SizedBox(width: 8),
        ],
      ),
      body: SafeArea(
        child: SingleChildScrollView(
          padding: const EdgeInsets.all(16),
          child: Center(
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 760),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  _StepHeader(
                    currentStep: state.currentStep,
                    isStreaming: state.isStreaming,
                    onSelectStep: state.setStep,
                  ),
                  const SizedBox(height: 16),
                  if (state.errorMessage != null) ...[
                    _ErrorBanner(
                      message: state.errorMessage!,
                      onDismiss: state.clearError,
                    ),
                    const SizedBox(height: 16),
                  ],
                  AnimatedSwitcher(
                    duration: const Duration(milliseconds: 180),
                    child: switch (state.currentStep) {
                      0 => const SetupAudioPage(key: ValueKey(0)),
                      1 => const NetworkSetupPage(key: ValueKey(1)),
                      2 => const ConnectPeerPage(key: ValueKey(2)),
                      _ => const LiveSessionPage(key: ValueKey(3)),
                    },
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class _StepHeader extends StatelessWidget {
  const _StepHeader({
    required this.currentStep,
    required this.isStreaming,
    required this.onSelectStep,
  });

  final int currentStep;
  final bool isStreaming;
  final ValueChanged<int> onSelectStep;

  static const _steps = [
    (icon: Icons.tune_outlined, label: 'Audio'),
    (icon: Icons.public_outlined, label: 'Network'),
    (icon: Icons.hub_outlined, label: 'Peer'),
    (icon: Icons.graphic_eq, label: 'Live'),
  ];

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    return Card(
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 10),
        child: Row(
          children: List.generate(_steps.length, (idx) {
            final step = _steps[idx];
            final active = idx == currentStep;
            final completed = idx < currentStep;
            final color =
                active
                    ? theme.colorScheme.primary
                    : completed
                    ? theme.colorScheme.secondary
                    : theme.colorScheme.onSurfaceVariant;

            return Expanded(
              child: InkWell(
                borderRadius: BorderRadius.circular(8),
                onTap: isStreaming && idx < 3 ? null : () => onSelectStep(idx),
                child: Container(
                  padding: const EdgeInsets.symmetric(vertical: 8),
                  decoration: BoxDecoration(
                    color:
                        active
                            ? theme.colorScheme.primary.withValues(alpha: 0.12)
                            : null,
                    borderRadius: BorderRadius.circular(8),
                  ),
                  child: Column(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      Icon(
                        completed ? Icons.check_circle_outline : step.icon,
                        size: 18,
                        color: color,
                      ),
                      const SizedBox(height: 4),
                      Text(
                        '${idx + 1}. ${step.label}',
                        overflow: TextOverflow.ellipsis,
                        style: theme.textTheme.labelSmall?.copyWith(
                          color: color,
                          fontWeight:
                              active ? FontWeight.w700 : FontWeight.w500,
                        ),
                      ),
                    ],
                  ),
                ),
              ),
            );
          }),
        ),
      ),
    );
  }
}

class _StatusBadge extends StatelessWidget {
  const _StatusBadge({required this.isStreaming});

  final bool isStreaming;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final color =
        isStreaming
            ? theme.colorScheme.secondary
            : theme.colorScheme.onSurfaceVariant;

    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 4),
      decoration: BoxDecoration(
        color: color.withValues(alpha: 0.12),
        borderRadius: BorderRadius.circular(20),
        border: Border.all(color: color.withValues(alpha: 0.4)),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Icon(
            isStreaming ? Icons.circle : Icons.pause_circle_outline,
            size: 10,
            color: color,
          ),
          const SizedBox(width: 6),
          Text(
            isStreaming ? 'LIVE' : 'IDLE',
            style: theme.textTheme.labelSmall?.copyWith(
              color: color,
              fontWeight: FontWeight.w700,
              letterSpacing: 0.6,
            ),
          ),
        ],
      ),
    );
  }
}

class _ErrorBanner extends StatelessWidget {
  const _ErrorBanner({required this.message, required this.onDismiss});

  final String message;
  final VoidCallback onDismiss;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
      decoration: BoxDecoration(
        color: theme.colorScheme.errorContainer,
        borderRadius: BorderRadius.circular(10),
      ),
      child: Row(
        children: [
          Icon(
            Icons.error_outline,
            size: 18,
            color: theme.colorScheme.onErrorContainer,
          ),
          const SizedBox(width: 10),
          Expanded(
            child: SelectableText(
              message,
              style: theme.textTheme.bodySmall?.copyWith(
                color: theme.colorScheme.onErrorContainer,
              ),
            ),
          ),
          IconButton(
            tooltip: 'Copy error',
            icon: Icon(
              Icons.content_copy_outlined,
              size: 16,
              color: theme.colorScheme.onErrorContainer,
            ),
            onPressed: () {
              Clipboard.setData(ClipboardData(text: message));
              ScaffoldMessenger.of(context).showSnackBar(
                const SnackBar(
                  content: Text('Error copied to clipboard'),
                  duration: Duration(seconds: 1),
                ),
              );
            },
          ),
          IconButton(
            icon: Icon(
              Icons.close,
              size: 16,
              color: theme.colorScheme.onErrorContainer,
            ),
            onPressed: onDismiss,
          ),
        ],
      ),
    );
  }
}
