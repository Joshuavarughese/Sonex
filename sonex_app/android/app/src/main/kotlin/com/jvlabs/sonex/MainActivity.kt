package com.jvlabs.sonex

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.media.AudioDeviceInfo
import android.media.AudioManager
import android.os.Build
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat
import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.MethodChannel

class MainActivity : FlutterActivity() {
    companion object {
        private const val CHANNEL = "com.jvlabs.sonex/audio"
        private const val REQ_RECORD_AUDIO = 1001

        init {
            try {
                System.loadLibrary("c++_shared")
                System.loadLibrary("sonex_ffi")
            } catch (_: UnsatisfiedLinkError) {
            }
        }
    }

    private external fun initNativeAudio(context: Context)

    private var pendingPermissionResult: MethodChannel.Result? = null

    override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
        super.configureFlutterEngine(flutterEngine)
        try {
            initNativeAudio(applicationContext)
        } catch (_: UnsatisfiedLinkError) {
        }

        MethodChannel(flutterEngine.dartExecutor.binaryMessenger, CHANNEL)
            .setMethodCallHandler { call, result ->
                when (call.method) {
                    "listDevices" -> {
                        val isInput = call.argument<Boolean>("isInput") ?: true
                        result.success(getAudioDevices(isInput))
                    }
                    "requestMicPermission" -> {
                        val granted = ContextCompat.checkSelfPermission(
                            this,
                            Manifest.permission.RECORD_AUDIO
                        ) == PackageManager.PERMISSION_GRANTED
                        if (granted) {
                            result.success(true)
                        } else {
                            pendingPermissionResult = result
                            ActivityCompat.requestPermissions(
                                this,
                                arrayOf(Manifest.permission.RECORD_AUDIO),
                                REQ_RECORD_AUDIO
                            )
                        }
                    }
                    else -> result.notImplemented()
                }
            }
    }

    override fun onRequestPermissionsResult(
        requestCode: Int,
        permissions: Array<out String>,
        grantResults: IntArray
    ) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        if (requestCode == REQ_RECORD_AUDIO) {
            val granted = grantResults.isNotEmpty() &&
                grantResults[0] == PackageManager.PERMISSION_GRANTED
            pendingPermissionResult?.success(granted)
            pendingPermissionResult = null
        }
    }

    private fun getAudioDevices(isInput: Boolean): List<Map<String, Any>> {
        val am = getSystemService(Context.AUDIO_SERVICE) as AudioManager
        val flag = if (isInput) {
            AudioManager.GET_DEVICES_INPUTS
        } else {
            AudioManager.GET_DEVICES_OUTPUTS
        }
        val devices = am.getDevices(flag)
        return devices.mapIndexed { idx, dev ->
            val label = deviceTypeLabel(dev.type)
            val product = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
                dev.productName?.toString()?.trim().orEmpty()
            } else {
                ""
            }
            val displayName = if (product.isNotEmpty() && !product.equals(label, ignoreCase = true)) {
                "$product ($label)"
            } else {
                label
            }
            mapOf(
                "id" to dev.id,
                "name" to displayName,
                "isDefault" to (idx == 0)
            )
        }
    }

    private fun deviceTypeLabel(type: Int): String = when (type) {
        AudioDeviceInfo.TYPE_BUILTIN_MIC -> "Built-in Mic"
        AudioDeviceInfo.TYPE_BUILTIN_SPEAKER -> "Phone Speaker"
        AudioDeviceInfo.TYPE_BUILTIN_EARPIECE -> "Earpiece"
        AudioDeviceInfo.TYPE_WIRED_HEADSET -> "Wired Headset"
        AudioDeviceInfo.TYPE_WIRED_HEADPHONES -> "Wired Headphones"
        AudioDeviceInfo.TYPE_BLUETOOTH_SCO -> "Bluetooth SCO"
        AudioDeviceInfo.TYPE_BLUETOOTH_A2DP -> "Bluetooth A2DP"
        AudioDeviceInfo.TYPE_USB_DEVICE -> "USB Audio"
        AudioDeviceInfo.TYPE_USB_HEADSET -> "USB Headset"
        else -> "Audio Device #$type"
    }
}
