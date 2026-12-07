import 'dart:io';

import 'package:flutter/services.dart';

import '../ffi/sonex_bindings.dart';

class DeviceService {
  static const MethodChannel _androidChannel = MethodChannel(
    'com.jvlabs.sonex/audio',
  );

  /// Enumerates audio devices:
  /// - On Android, queries Kotlin `AudioManager.getDevices(...)` for real device IDs.
  /// - On Desktop (Windows/macOS/Linux), queries Rust `sonex_list_devices_json`.
  static Future<List<AudioDeviceItem>> listDevices({
    required bool isInput,
    SonexNative? native,
  }) async {
    if (Platform.isAndroid) {
      try {
        final raw = await _androidChannel.invokeMethod<List<dynamic>>(
          'listDevices',
          {'isInput': isInput},
        );
        if (raw == null) return const [];
        return raw.map((e) {
          final m = Map<String, dynamic>.from(e as Map);
          return AudioDeviceItem(
            id: (m['id'] as num).toInt(),
            name: m['name'] as String? ?? 'Unknown',
            isDefault: m['isDefault'] as bool? ?? false,
          );
        }).toList();
      } catch (_) {
        return const [];
      }
    }
    return native?.listDevices(isInput) ?? const [];
  }

  /// Requests microphone permission on Android before starting capture.
  static Future<bool> ensureMicPermission() async {
    if (!Platform.isAndroid) return true;
    try {
      final granted = await _androidChannel.invokeMethod<bool>(
        'requestMicPermission',
      );
      return granted ?? true;
    } catch (_) {
      return true;
    }
  }
}
