import 'dart:async';
import 'dart:ffi';
import 'dart:io';

import 'package:flutter/material.dart';

import '../ffi/sonex_bindings.dart';
import '../platform/device_service.dart';

enum StreamMode {
  sendOnly(1, 'Send Only'),
  receiveOnly(2, 'Receive Only'),
  duplex(3, 'Bi-Directional');

  const StreamMode(this.code, this.label);
  final int code;
  final String label;
}

enum AudioCodecMode {
  pcmI16(1, 'PCM (Raw)'),
  opus(3, 'Opus (Low BW)');

  const AudioCodecMode(this.code, this.label);
  final int code;
  final String label;
}

class AppState extends ChangeNotifier {
  AppState() {
    _native = SonexNative.tryOpen();
    if (_native == null) {
      _errorMessage =
          'Native engine (sonex_ffi) not found: ${SonexNative.lastLoadError ?? "unknown error"}';
    }
    refreshDevices();
    refreshLocalIps();
  }

  SonexNative? _native;
  Pointer<Void> _handle = nullptr;
  Timer? _pollTimer;

  // Shared UI / Theme & Page state
  ThemeMode _themeMode = ThemeMode.dark;
  ThemeMode get themeMode => _themeMode;

  int _currentStep = 0;
  int get currentStep => _currentStep;

  bool _isLocalNetwork = true;
  bool get isLocalNetwork => _isLocalNetwork;

  // Session configuration
  StreamMode _streamMode = StreamMode.duplex;
  StreamMode get streamMode => _streamMode;

  String _bindAddr = '0.0.0.0:50000';
  String get bindAddr => _bindAddr;

  String _peerAddr = '';
  String get peerAddr => _peerAddr;

  int _sampleRate = 48000;
  int get sampleRate => _sampleRate;

  int _channels = 1;
  int get channels => _channels;

  int _frameDurationMs = 10;
  int get frameDurationMs => _frameDurationMs;

  AudioCodecMode _codecMode = AudioCodecMode.pcmI16;
  AudioCodecMode get codecMode => _codecMode;

  bool _vadEnabled = false;
  bool get vadEnabled => _vadEnabled;

  double _vadThreshold = 0.008;
  double get vadThreshold => _vadThreshold;

  int _vadHangoverMs = 300;
  int get vadHangoverMs => _vadHangoverMs;

  // Audio devices & gains
  List<AudioDeviceItem> _inputDevices = const [];
  List<AudioDeviceItem> get inputDevices => _inputDevices;

  List<AudioDeviceItem> _outputDevices = const [];
  List<AudioDeviceItem> get outputDevices => _outputDevices;

  int _selectedInputId = -1;
  int get selectedInputId => _selectedInputId;

  int _selectedOutputId = -1;
  int get selectedOutputId => _selectedOutputId;

  double _inputGain = 1.0;
  double get inputGain => _inputGain;

  double _outputGain = 1.0;
  double get outputGain => _outputGain;

  bool _muted = false;
  bool get muted => _muted;

  // Network / STUN / Runtime state
  bool _isStreaming = false;
  bool get isStreaming => _isStreaming;

  bool _isProbingStun = false;
  bool get isProbingStun => _isProbingStun;

  String _localAddr = '';
  String get localAddr => _localAddr;

  List<String> _localLanIps = const [];
  List<String> get localLanIps => _localLanIps;

  String get localPort {
    final idx = _bindAddr.lastIndexOf(':');
    if (idx != -1 && idx + 1 < _bindAddr.length) {
      return _bindAddr.substring(idx + 1);
    }
    return '50000';
  }

  List<String> get localLanEndpoints =>
      _localLanIps.map((ip) => '$ip:$localPort').toList();

  String _latchedPeerAddr = '';
  String get latchedPeerAddr => _latchedPeerAddr;

  NatProbeResult? _natProbe;
  NatProbeResult? get natProbe => _natProbe;

  SonexStats _stats = const SonexStats();
  SonexStats get stats => _stats;

  String? _errorMessage;
  String? get errorMessage => _errorMessage;

  bool get isNativeAvailable => _native != null;

  void setThemeMode(ThemeMode mode) {
    if (_themeMode == mode) return;
    _themeMode = mode;
    notifyListeners();
  }

  void toggleTheme() {
    setThemeMode(
      _themeMode == ThemeMode.dark ? ThemeMode.light : ThemeMode.dark,
    );
  }

  void setStep(int step) {
    final clamped = step.clamp(0, 3);
    if (_currentStep == clamped) return;
    _currentStep = clamped;
    notifyListeners();
  }

  void nextStep() => setStep(_currentStep + 1);

  void prevStep() => setStep(_currentStep - 1);

  void setIsLocalNetwork(bool value) {
    if (_isLocalNetwork == value) return;
    _isLocalNetwork = value;
    notifyListeners();
  }

  void setStreamMode(StreamMode mode) {
    if (_isStreaming || _streamMode == mode) return;
    _streamMode = mode;
    notifyListeners();
  }

  void setBindAddr(String addr) {
    _bindAddr = addr.trim();
  }

  void setPeerAddr(String addr) {
    _peerAddr = addr.trim();
    if (_native != null && _handle != nullptr && _peerAddr.isNotEmpty) {
      _native!.setPeer(_handle, _peerAddr);
    }
  }

  void setAudioFormat({int? sampleRate, int? channels, int? frameDurationMs}) {
    if (_isStreaming) return;
    if (sampleRate != null) _sampleRate = sampleRate;
    if (channels != null) _channels = channels;
    if (frameDurationMs != null) _frameDurationMs = frameDurationMs;
    if (_codecMode == AudioCodecMode.opus && _sampleRate == 44100) {
      _sampleRate = 48000;
    }
    notifyListeners();
  }

  void setCodecMode(AudioCodecMode mode) {
    if (_isStreaming || _codecMode == mode) return;
    _codecMode = mode;
    if (_codecMode == AudioCodecMode.opus && _sampleRate == 44100) {
      _sampleRate = 48000;
    }
    notifyListeners();
  }

  void setVad({bool? enabled, double? threshold, int? hangoverMs}) {
    if (enabled != null) _vadEnabled = enabled;
    if (threshold != null) _vadThreshold = threshold.clamp(0.001, 0.15);
    if (hangoverMs != null) _vadHangoverMs = hangoverMs.clamp(50, 1000);
    if (_native != null && _handle != nullptr) {
      _native!.setVad(_handle, _vadEnabled, _vadThreshold, _vadHangoverMs);
    }
    notifyListeners();
  }

  void setSelectedInput(int id) {
    _selectedInputId = id;
    if (_native != null && _handle != nullptr && !_isStreaming) {
      _native!.setDeviceIds(_handle, _selectedInputId, _selectedOutputId);
    }
    notifyListeners();
  }

  void setSelectedOutput(int id) {
    _selectedOutputId = id;
    if (_native != null && _handle != nullptr && !_isStreaming) {
      _native!.setDeviceIds(_handle, _selectedInputId, _selectedOutputId);
    }
    notifyListeners();
  }

  void setInputGain(double gain) {
    _inputGain = gain.clamp(0.0, 2.0);
    if (_native != null && _handle != nullptr) {
      _native!.setInputGain(_handle, _inputGain);
    }
    notifyListeners();
  }

  void setOutputGain(double gain) {
    _outputGain = gain.clamp(0.0, 2.0);
    if (_native != null && _handle != nullptr) {
      _native!.setOutputGain(_handle, _outputGain);
    }
    notifyListeners();
  }

  void toggleMuted() {
    _muted = !_muted;
    if (_native != null && _handle != nullptr) {
      _native!.setMuted(_handle, _muted);
    }
    notifyListeners();
  }

  void clearError() {
    _errorMessage = null;
    notifyListeners();
  }

  void testOutputSpeaker() {
    _errorMessage = null;
    if (_native == null) {
      _errorMessage = 'Native engine library (sonex_ffi) is not loaded.';
      notifyListeners();
      return;
    }
    final rc = _native!.testOutputTone(
      outputId: _selectedOutputId,
      durationMs: 650,
    );
    if (rc != 0) {
      _errorMessage = 'Failed to play test tone on selected output device.';
      notifyListeners();
    }
  }

  Future<void> refreshLocalIps() async {
    try {
      final interfaces = await NetworkInterface.list(
        includeLoopback: false,
        type: InternetAddressType.IPv4,
      );
      final ips = <String>[];
      for (final iface in interfaces) {
        for (final addr in iface.addresses) {
          if (!addr.isLoopback && !ips.contains(addr.address)) {
            ips.add(addr.address);
          }
        }
      }
      _localLanIps = ips;
      notifyListeners();
    } catch (_) {
      // Ignore interface enumeration errors on restricted platforms.
    }
  }

  Future<void> refreshDevices() async {
    final inputs = await DeviceService.listDevices(
      isInput: true,
      native: _native,
    );
    final outputs = await DeviceService.listDevices(
      isInput: false,
      native: _native,
    );
    _inputDevices = inputs;
    _outputDevices = outputs;
    notifyListeners();
  }

  bool _ensureHandle() {
    if (_native == null) {
      _errorMessage = 'Native engine library (sonex_ffi) is not loaded.';
      notifyListeners();
      return false;
    }
    if (_handle != nullptr) return true;

    final h = _native!.create(
      direction: _streamMode.code,
      bindAddr: _bindAddr.isEmpty ? '0.0.0.0:0' : _bindAddr,
      inputId: _selectedInputId,
      outputId: _selectedOutputId,
      sampleRate: _sampleRate,
      channels: _channels,
      frameDurationMs: _frameDurationMs,
    );
    if (h == nullptr) {
      _errorMessage = 'Failed to bind UDP socket on $_bindAddr.';
      notifyListeners();
      return false;
    }
    _handle = h;
    _localAddr = _native!.getLocalAddr(_handle);
    _native!.setCodec(_handle, _codecMode.code);
    _native!.setVad(_handle, _vadEnabled, _vadThreshold, _vadHangoverMs);
    _native!.setInputGain(_handle, _inputGain);
    _native!.setOutputGain(_handle, _outputGain);
    _native!.setMuted(_handle, _muted);
    if (_peerAddr.isNotEmpty) {
      _native!.setPeer(_handle, _peerAddr);
    }
    return true;
  }

  Future<void> probeStun() async {
    _errorMessage = null;
    if (!_ensureHandle()) return;
    _isProbingStun = true;
    notifyListeners();

    await Future<void>.delayed(const Duration(milliseconds: 10));
    final res = _native!.probeNat(_handle);
    _natProbe = res;
    if (res == null) {
      _errorMessage =
          'STUN discovery failed: ${SonexNative.lastStunError ?? "Check internet connection or UDP access."}';
    }
    _isProbingStun = false;
    notifyListeners();
  }

  void sendPunch() {
    _errorMessage = null;
    if (_peerAddr.isEmpty) {
      _errorMessage = 'Enter a Peer IP:Port before sending hole-punch probes.';
      notifyListeners();
      return;
    }
    if (!_ensureHandle()) return;
    final stride = _natProbe?.stride ?? 0;
    final rc = _native!.punchSmart(
      _handle,
      _peerAddr,
      stride: stride,
      window: stride != 0 ? 4 : 0,
      attempts: 6,
      intervalMs: 40,
    );
    if (rc != 0) {
      _errorMessage = 'Invalid peer address format (expected IP:Port).';
    }
    notifyListeners();
  }

  Future<void> startStream() async {
    _errorMessage = null;
    if (_isStreaming) return;

    final hasPerm = await DeviceService.ensureMicPermission();
    if (!hasPerm && _streamMode != StreamMode.receiveOnly) {
      _errorMessage = 'Microphone permission denied.';
      notifyListeners();
      return;
    }

    // Recreate handle so stream direction/format/device selection is fresh.
    if (_handle != nullptr && _native != null) {
      _native!.destroy(_handle);
      _handle = nullptr;
    }
    if (!_ensureHandle()) return;

    if (_peerAddr.isNotEmpty) {
      _native!.setPeer(_handle, _peerAddr);
    }

    final rc = _native!.start(_handle);
    if (rc != 0) {
      _errorMessage = 'Failed to start audio stream (error $rc).';
      notifyListeners();
      return;
    }

    _isStreaming = true;
    _currentStep = 3;
    _pollTimer?.cancel();
    _pollTimer = Timer.periodic(const Duration(milliseconds: 50), (_) {
      if (_native == null || _handle == nullptr) return;
      _stats = _native!.getStats(_handle);
      _latchedPeerAddr = _native!.getPeerAddr(_handle);
      notifyListeners();
    });
    notifyListeners();
  }

  void stopStream() {
    _pollTimer?.cancel();
    _pollTimer = null;
    if (_native != null && _handle != nullptr) {
      _native!.stop(_handle);
      _stats = _native!.getStats(_handle);
    }
    _isStreaming = false;
    notifyListeners();
  }

  @override
  void dispose() {
    _pollTimer?.cancel();
    if (_native != null && _handle != nullptr) {
      _native!.stop(_handle);
      _native!.destroy(_handle);
      _handle = nullptr;
    }
    super.dispose();
  }
}

class AppStateScope extends InheritedNotifier<AppState> {
  const AppStateScope({
    super.key,
    required AppState state,
    required super.child,
  }) : super(notifier: state);

  static AppState of(BuildContext context) {
    final scope = context.dependOnInheritedWidgetOfExactType<AppStateScope>();
    assert(scope != null, 'AppStateScope not found in widget tree');
    return scope!.notifier!;
  }
}
