import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

import 'package:sonex/main.dart';

void main() {
  testWidgets('SonexApp navigates 4-step flow and toggles shared theme', (
    WidgetTester tester,
  ) async {
    tester.view.physicalSize = const Size(1080, 1920);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);

    await tester.pumpWidget(const SonexApp());
    await tester.pumpAndSettle();

    // Step 1: Audio Setup (with Test output button)
    expect(find.text('Step 1: Mode & Audio Devices'), findsOneWidget);
    expect(find.text('Test'), findsOneWidget);

    // Step 2: Network & Discovery
    await tester.ensureVisible(find.text('Next: Network Setup'));
    await tester.tap(find.text('Next: Network Setup'));
    await tester.pumpAndSettle();
    expect(find.text('Step 2: Network & Discovery'), findsOneWidget);

    // Step 3: Connect to Peer
    await tester.ensureVisible(find.text('Next: Connect Peer'));
    await tester.tap(find.text('Next: Connect Peer'));
    await tester.pumpAndSettle();
    expect(find.text('Step 3: Connect to Peer'), findsOneWidget);

    // Step 4: Live Session (Volume Levels + Telemetry)
    await tester.ensureVisible(find.text('4. Live'));
    await tester.tap(find.text('4. Live'));
    await tester.pumpAndSettle();
    expect(find.text('Volume Levels & Controls'), findsOneWidget);
    expect(find.text('Live Telemetry'), findsOneWidget);

    // Toggle theme via AppBar icon button
    await tester.tap(find.byIcon(Icons.light_mode_outlined));
    await tester.pump();
    expect(find.byIcon(Icons.dark_mode_outlined), findsOneWidget);
  });
}
