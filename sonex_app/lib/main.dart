import 'package:flutter/material.dart';

import 'screens/home_screen.dart';
import 'state/app_state.dart';
import 'theme/sonex_theme.dart';

void main() {
  WidgetsFlutterBinding.ensureInitialized();
  runApp(const SonexApp());
}

class SonexApp extends StatefulWidget {
  const SonexApp({super.key});

  @override
  State<SonexApp> createState() => _SonexAppState();
}

class _SonexAppState extends State<SonexApp> {
  final AppState _state = AppState();

  @override
  void dispose() {
    _state.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return AppStateScope(
      state: _state,
      child: AnimatedBuilder(
        animation: _state,
        builder: (context, _) {
          return MaterialApp(
            title: 'Sonex',
            debugShowCheckedModeBanner: false,
            theme: SonexTheme.light(),
            darkTheme: SonexTheme.dark(),
            themeMode: _state.themeMode,
            home: const HomeScreen(),
          );
        },
      ),
    );
  }
}
