import 'dart:convert';
import 'dart:ffi';
import 'dart:io';

import 'package:ffi/ffi.dart';
import 'package:flutter/foundation.dart';

/// Mirrors `SonexStatsC` in `sonex-ffi/src/lib.rs`.
final class SonexStatsStruct extends Struct {
  @Uint64()
  external int packetsSent;

  @Uint64()
  external int packetsReceived;

  @Uint64()
  external int bytesSent;

  @Uint64()
  external int bytesReceived;

  @Uint64()
  external int droppedLate;

  @Uint64()
  external int droppedOverflow;

  @Uint64()
  external int lostFrames;

  @Float()
  external double pingMs;

  @Float()
  external double estimatedLatencyMs;

  @Float()
  external double inputPeak;

  @Float()
  external double outputPeak;

  @Uint32()
  external int jitterDepthFrames;

  @Uint8()
  external int muted;

  @Uint8()
  external int running;
}

class SonexStats {
  const SonexStats({
    this.packetsSent = 0,
    this.packetsReceived = 0,
    this.bytesSent = 0,
    this.bytesReceived = 0,
    this.droppedLate = 0,
    this.droppedOverflow = 0,
    this.lostFrames = 0,
    this.pingMs = -1,
    this.estimatedLatencyMs = 0,
    this.inputPeak = 0,
    this.outputPeak = 0,
    this.jitterDepthFrames = 0,
    this.muted = false,
    this.running = false,
  });

  final int packetsSent;
  final int packetsReceived;
  final int bytesSent;
  final int bytesReceived;
  final int droppedLate;
  final int droppedOverflow;
  final int lostFrames;
  final double pingMs;
  final double estimatedLatencyMs;
  final double inputPeak;
  final double outputPeak;
  final int jitterDepthFrames;
  final bool muted;
  final bool running;
}

class AudioDeviceItem {
  const AudioDeviceItem({
    required this.id,
    required this.name,
    required this.isDefault,
  });

  final int id;
  final String name;
  final bool isDefault;
}

class NatProbeResult {
  const NatProbeResult({
    required this.natType,
    required this.stride,
    required this.publicAddr,
  });

  final String natType; // "cone", "symmetric", "unknown"
  final int stride;
  final String publicAddr;
}

typedef _CreateWithIdsNative = Pointer<Void> Function(
  Uint8 direction,
  Pointer<Utf8> bindAddr,
  Int32 inputId,
  Int32 outputId,
  Pointer<Utf8> inputName,
  Pointer<Utf8> outputName,
  Uint32 sampleRate,
  Uint8 channels,
  Uint16 frameDurationMs,
);
typedef _CreateWithIdsDart = Pointer<Void> Function(
  int direction,
  Pointer<Utf8> bindAddr,
  int inputId,
  int outputId,
  Pointer<Utf8> inputName,
  Pointer<Utf8> outputName,
  int sampleRate,
  int channels,
  int frameDurationMs,
);

typedef _DestroyNative = Void Function(Pointer<Void> handle);
typedef _DestroyDart = void Function(Pointer<Void> handle);

typedef _SetDeviceIdsNative = Int32 Function(
  Pointer<Void> handle,
  Int32 inputId,
  Int32 outputId,
);
typedef _SetDeviceIdsDart = int Function(
  Pointer<Void> handle,
  int inputId,
  int outputId,
);

typedef _SetStrNative = Int32 Function(
  Pointer<Void> handle,
  Pointer<Utf8> str,
);
typedef _SetStrDart = int Function(
  Pointer<Void> handle,
  Pointer<Utf8> str,
);

typedef _GetStrNative = Int32 Function(
  Pointer<Void> handle,
  Pointer<Utf8> outBuf,
  Size bufLen,
);
typedef _GetStrDart = int Function(
  Pointer<Void> handle,
  Pointer<Utf8> outBuf,
  int bufLen,
);

typedef _PunchSmartNative = Int32 Function(
  Pointer<Void> handle,
  Pointer<Utf8> peerAddr,
  Int32 stride,
  Uint16 window,
  Uint32 attempts,
  Uint32 intervalMs,
);
typedef _PunchSmartDart = int Function(
  Pointer<Void> handle,
  Pointer<Utf8> peerAddr,
  int stride,
  int window,
  int attempts,
  int intervalMs,
);

typedef _HandleOnlyNative = Int32 Function(Pointer<Void> handle);
typedef _HandleOnlyDart = int Function(Pointer<Void> handle);

typedef _SetBoolNative = Int32 Function(Pointer<Void> handle, Bool value);
typedef _SetBoolDart = int Function(Pointer<Void> handle, bool value);

typedef _SetFloatNative = Int32 Function(Pointer<Void> handle, Float value);
typedef _SetFloatDart = int Function(Pointer<Void> handle, double value);

typedef _SetCodecNative = Int32 Function(Pointer<Void> handle, Uint8 codec);
typedef _SetCodecDart = int Function(Pointer<Void> handle, int codec);

typedef _SetVadNative = Int32 Function(
  Pointer<Void> handle,
  Bool enabled,
  Float threshold,
  Uint32 hangoverMs,
);
typedef _SetVadDart = int Function(
  Pointer<Void> handle,
  bool enabled,
  double threshold,
  int hangoverMs,
);

typedef _GetStatsNative = Int32 Function(
  Pointer<Void> handle,
  Pointer<SonexStatsStruct> outStats,
);
typedef _GetStatsDart = int Function(
  Pointer<Void> handle,
  Pointer<SonexStatsStruct> outStats,
);

typedef _ListDevicesJsonNative = Int32 Function(
  Bool isInput,
  Pointer<Utf8> outBuf,
  Size bufLen,
);
typedef _ListDevicesJsonDart = int Function(
  bool isInput,
  Pointer<Utf8> outBuf,
  int bufLen,
);

typedef _TestOutputToneNative = Int32 Function(
  Int32 outputId,
  Pointer<Utf8> outputName,
  Uint32 durationMs,
);
typedef _TestOutputToneDart = int Function(
  int outputId,
  Pointer<Utf8> outputName,
  int durationMs,
);

class SonexNative {
  SonexNative._(this._lib) {
    _createWithIds = _lib
        .lookup<NativeFunction<_CreateWithIdsNative>>('sonex_create_with_ids')
        .asFunction();
    _destroy = _lib
        .lookup<NativeFunction<_DestroyNative>>('sonex_destroy')
        .asFunction();
    _setDeviceIds = _lib
        .lookup<NativeFunction<_SetDeviceIdsNative>>('sonex_set_device_ids')
        .asFunction();
    _setPeer = _lib
        .lookup<NativeFunction<_SetStrNative>>('sonex_set_peer')
        .asFunction();
    _getLocalAddr = _lib
        .lookup<NativeFunction<_GetStrNative>>('sonex_get_local_addr')
        .asFunction();
    _getPeerAddr = _lib
        .lookup<NativeFunction<_GetStrNative>>('sonex_get_peer_addr')
        .asFunction();
    _probeNat = _lib
        .lookup<NativeFunction<_GetStrNative>>('sonex_probe_nat')
        .asFunction();
    _punchSmart = _lib
        .lookup<NativeFunction<_PunchSmartNative>>('sonex_punch_smart')
        .asFunction();
    _start = _lib
        .lookup<NativeFunction<_HandleOnlyNative>>('sonex_start')
        .asFunction();
    _stop = _lib
        .lookup<NativeFunction<_HandleOnlyNative>>('sonex_stop')
        .asFunction();
    _setMuted = _lib
        .lookup<NativeFunction<_SetBoolNative>>('sonex_set_muted')
        .asFunction();
    _setInputGain = _lib
        .lookup<NativeFunction<_SetFloatNative>>('sonex_set_input_gain')
        .asFunction();
    _setOutputGain = _lib
        .lookup<NativeFunction<_SetFloatNative>>('sonex_set_output_gain')
        .asFunction();
    _setCodec = _lib
        .lookup<NativeFunction<_SetCodecNative>>('sonex_set_codec')
        .asFunction();
    _setVad = _lib
        .lookup<NativeFunction<_SetVadNative>>('sonex_set_vad')
        .asFunction();
    _getStats = _lib
        .lookup<NativeFunction<_GetStatsNative>>('sonex_get_stats')
        .asFunction();
    _listDevicesJson = _lib
        .lookup<NativeFunction<_ListDevicesJsonNative>>(
          'sonex_list_devices_json',
        )
        .asFunction();
    _testOutputTone = _lib
        .lookup<NativeFunction<_TestOutputToneNative>>(
          'sonex_test_output_tone',
        )
        .asFunction();
  }

  final DynamicLibrary _lib;
  late final _CreateWithIdsDart _createWithIds;
  late final _DestroyDart _destroy;
  late final _SetDeviceIdsDart _setDeviceIds;
  late final _SetStrDart _setPeer;
  late final _GetStrDart _getLocalAddr;
  late final _GetStrDart _getPeerAddr;
  late final _GetStrDart _probeNat;
  late final _PunchSmartDart _punchSmart;
  late final _HandleOnlyDart _start;
  late final _HandleOnlyDart _stop;
  late final _SetBoolDart _setMuted;
  late final _SetFloatDart _setInputGain;
  late final _SetFloatDart _setOutputGain;
  late final _SetCodecDart _setCodec;
  late final _SetVadDart _setVad;
  late final _GetStatsDart _getStats;
  late final _ListDevicesJsonDart _listDevicesJson;
  late final _TestOutputToneDart _testOutputTone;

  static String? lastLoadError;

  static SonexNative? tryOpen() {
    lastLoadError = null;
    if (Platform.isAndroid) {
      try {
        DynamicLibrary.open('libc++_shared.so');
      } catch (_) {}
    }
    final candidates = _libraryCandidates();
    final errors = <String>[];
    for (final path in candidates) {
      try {
        final lib = DynamicLibrary.open(path);
        return SonexNative._(lib);
      } catch (e) {
        errors.add('$path: $e');
      }
    }
    lastLoadError = errors.join('\n');
    debugPrint('[SonexFFI] Failed to load native library:\n$lastLoadError');
    return null;
  }

  static List<String> _libraryCandidates() {
    if (Platform.isMacOS) {
      final exeDir = File(Platform.resolvedExecutable).parent;
      final bundledDylib =
          '${exeDir.parent.path}/Frameworks/libsonex_ffi.dylib';
      return [
        bundledDylib,
        'libsonex_ffi.dylib',
        '../target/release/libsonex_ffi.dylib',
        '../target/debug/libsonex_ffi.dylib',
        'target/release/libsonex_ffi.dylib',
        'target/debug/libsonex_ffi.dylib',
      ];
    }
    if (Platform.isWindows) {
      return [
        'sonex_ffi.dll',
        r'..\target\release\sonex_ffi.dll',
        r'..\target\debug\sonex_ffi.dll',
        r'target\release\sonex_ffi.dll',
        r'target\debug\sonex_ffi.dll',
      ];
    }
    if (Platform.isAndroid) {
      return ['libsonex_ffi.so'];
    }
    final exeDir = File(Platform.resolvedExecutable).parent;
    return [
      '${exeDir.path}/lib/libsonex_ffi.so',
      'libsonex_ffi.so',
      '../target/release/libsonex_ffi.so',
      '../target/debug/libsonex_ffi.so',
    ];
  }

  Pointer<Void> create({
    required int direction,
    String bindAddr = '0.0.0.0:0',
    int inputId = -1,
    int outputId = -1,
    int sampleRate = 48000,
    int channels = 1,
    int frameDurationMs = 10,
  }) {
    final bindPtr = bindAddr.toNativeUtf8();
    try {
      return _createWithIds(
        direction,
        bindPtr,
        inputId,
        outputId,
        nullptr,
        nullptr,
        sampleRate,
        channels,
        frameDurationMs,
      );
    } finally {
      calloc.free(bindPtr);
    }
  }

  void destroy(Pointer<Void> handle) {
    if (handle != nullptr) {
      _destroy(handle);
    }
  }

  int setDeviceIds(Pointer<Void> handle, int inputId, int outputId) {
    return _setDeviceIds(handle, inputId, outputId);
  }

  int setPeer(Pointer<Void> handle, String peerAddr) {
    final ptr = peerAddr.toNativeUtf8();
    try {
      return _setPeer(handle, ptr);
    } finally {
      calloc.free(ptr);
    }
  }

  String getLocalAddr(Pointer<Void> handle) => _readStr(handle, _getLocalAddr);

  String getPeerAddr(Pointer<Void> handle) => _readStr(handle, _getPeerAddr);

  static String? lastStunError;

  NatProbeResult? probeNat(Pointer<Void> handle) {
    lastStunError = null;
    const bufSize = 256;
    final buf = calloc<Uint8>(bufSize).cast<Utf8>();
    try {
      final rc = _probeNat(handle, buf, bufSize);
      final raw = buf.toDartString();
      if (rc != 0) {
        if (raw.startsWith('err|')) {
          lastStunError = raw.substring(4);
        }
        return null;
      }
      if (raw.isEmpty) return null;
      final parts = raw.split('|');
      if (parts.length != 2) return null;
      final kindPart = parts[0];
      if (kindPart.startsWith('symmetric:')) {
        final stride = int.tryParse(kindPart.split(':').last) ?? 0;
        return NatProbeResult(
          natType: 'symmetric',
          stride: stride,
          publicAddr: parts[1],
        );
      }
      return NatProbeResult(
        natType: kindPart,
        stride: 0,
        publicAddr: parts[1],
      );
    } catch (e) {
      lastStunError = e.toString();
      return null;
    } finally {
      calloc.free(buf);
    }
  }

  int punchSmart(
    Pointer<Void> handle,
    String peerAddr, {
    int stride = 0,
    int window = 4,
    int attempts = 6,
    int intervalMs = 40,
  }) {
    final ptr = peerAddr.toNativeUtf8();
    try {
      return _punchSmart(handle, ptr, stride, window, attempts, intervalMs);
    } finally {
      calloc.free(ptr);
    }
  }

  int start(Pointer<Void> handle) => _start(handle);

  int stop(Pointer<Void> handle) => _stop(handle);

  int setMuted(Pointer<Void> handle, bool muted) => _setMuted(handle, muted);

  int setInputGain(Pointer<Void> handle, double gain) =>
      _setInputGain(handle, gain);

  int setOutputGain(Pointer<Void> handle, double gain) =>
      _setOutputGain(handle, gain);

  int setCodec(Pointer<Void> handle, int codec) => _setCodec(handle, codec);

  int setVad(
    Pointer<Void> handle,
    bool enabled,
    double threshold,
    int hangoverMs,
  ) => _setVad(handle, enabled, threshold, hangoverMs);

  int testOutputTone({int outputId = -1, int durationMs = 650}) =>
      _testOutputTone(outputId, nullptr, durationMs);

  SonexStats getStats(Pointer<Void> handle) {
    final ptr = calloc<SonexStatsStruct>();
    try {
      final rc = _getStats(handle, ptr);
      if (rc != 0) return const SonexStats();
      final s = ptr.ref;
      return SonexStats(
        packetsSent: s.packetsSent,
        packetsReceived: s.packetsReceived,
        bytesSent: s.bytesSent,
        bytesReceived: s.bytesReceived,
        droppedLate: s.droppedLate,
        droppedOverflow: s.droppedOverflow,
        lostFrames: s.lostFrames,
        pingMs: s.pingMs,
        estimatedLatencyMs: s.estimatedLatencyMs,
        inputPeak: s.inputPeak,
        outputPeak: s.outputPeak,
        jitterDepthFrames: s.jitterDepthFrames,
        muted: s.muted != 0,
        running: s.running != 0,
      );
    } finally {
      calloc.free(ptr);
    }
  }

  List<AudioDeviceItem> listDevices(bool isInput) {
    const bufSize = 8192;
    final buf = calloc<Uint8>(bufSize).cast<Utf8>();
    try {
      final rc = _listDevicesJson(isInput, buf, bufSize);
      if (rc != 0) return const [];
      final raw = buf.toDartString();
      if (raw.isEmpty) return const [];
      final decoded = jsonDecode(raw) as List<dynamic>;
      return decoded.map((e) {
        final m = e as Map<String, dynamic>;
        return AudioDeviceItem(
          id: (m['id'] as num).toInt(),
          name: m['name'] as String,
          isDefault: m['is_default'] as bool? ?? false,
        );
      }).toList();
    } catch (_) {
      return const [];
    } finally {
      calloc.free(buf);
    }
  }

  String _readStr(Pointer<Void> handle, _GetStrDart fn) {
    const bufSize = 256;
    final buf = calloc<Uint8>(bufSize).cast<Utf8>();
    try {
      final rc = fn(handle, buf, bufSize);
      if (rc != 0) return '';
      return buf.toDartString();
    } finally {
      calloc.free(buf);
    }
  }
}
