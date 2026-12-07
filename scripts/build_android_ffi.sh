#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
JNI_DIR="$ROOT_DIR/sonex_app/android/app/src/main/jniLibs"

# Resolve Android NDK directory (arg 1, env var, or SDK default).
NDK_DIR="${1:-${ANDROID_NDK_HOME:-}}"
if [ -z "$NDK_DIR" ] && [ -d "$HOME/Library/Android/sdk/ndk" ]; then
  NDK_DIR="$(ls -1d "$HOME/Library/Android/sdk/ndk"/* 2>/dev/null | sort -V | tail -n 1 || true)"
fi
if [ -z "$NDK_DIR" ] && [ -d "${ANDROID_HOME:-$HOME/Android/Sdk}/ndk" ]; then
  NDK_DIR="$(ls -1d "${ANDROID_HOME:-$HOME/Android/Sdk}/ndk"/* 2>/dev/null | sort -V | tail -n 1 || true)"
fi

if [ -z "$NDK_DIR" ] || [ ! -d "$NDK_DIR" ]; then
  echo "Error: Android NDK not found. Pass NDK path or set ANDROID_NDK_HOME." >&2
  exit 1
fi

HOST_OS="$(uname -s)"
case "$HOST_OS" in
  Darwin) HOST_TAG="darwin-x86_64" ;;
  Linux)  HOST_TAG="linux-x86_64" ;;
  *)
    echo "Unsupported host OS for this script: $HOST_OS" >&2
    exit 1
    ;;
esac

TOOLCHAIN="$NDK_DIR/toolchains/llvm/prebuilt/$HOST_TAG/bin"
if [ ! -d "$TOOLCHAIN" ]; then
  echo "Error: NDK toolchain not found at $TOOLCHAIN" >&2
  exit 1
fi

export PATH="$HOME/.cargo/bin:$PATH"

build_abi() {
  local target="$1"
  local abi="$2"
  local clang_prefix="$3"
  local env_prefix="$4"
  local upper_prefix="$5"
  local sysroot_triple="$6"

  echo "[sonex-ffi] Building $abi ($target)..."
  local cxx_dir="$NDK_DIR/toolchains/llvm/prebuilt/$HOST_TAG/sysroot/usr/lib/$sysroot_triple"
  env \
    "SONEX_ANDROID_API_LIBDIR=$cxx_dir/24" \
    "SONEX_ANDROID_CXX_LIBDIR=$cxx_dir" \
    "CC_${env_prefix}=$TOOLCHAIN/${clang_prefix}24-clang" \
    "CXX_${env_prefix}=$TOOLCHAIN/${clang_prefix}24-clang++" \
    "AR_${env_prefix}=$TOOLCHAIN/llvm-ar" \
    "CARGO_TARGET_${upper_prefix}_LINKER=$TOOLCHAIN/${clang_prefix}24-clang++" \
    cargo build --manifest-path "$ROOT_DIR/Cargo.toml" --release --target "$target" -p sonex-ffi

  mkdir -p "$JNI_DIR/$abi"
  cp -f "$ROOT_DIR/target/$target/release/libsonex_ffi.so" "$JNI_DIR/$abi/libsonex_ffi.so"
  cp -f "$cxx_dir/libc++_shared.so" "$JNI_DIR/$abi/libc++_shared.so"
}

build_abi "aarch64-linux-android"   "arm64-v8a"   "aarch64-linux-android"    "aarch64_linux_android"   "AARCH64_LINUX_ANDROID"   "aarch64-linux-android"
build_abi "armv7-linux-androideabi" "armeabi-v7a" "armv7a-linux-androideabi" "armv7_linux_androideabi" "ARMV7_LINUX_ANDROIDEABI" "arm-linux-androideabi"
build_abi "x86_64-linux-android"    "x86_64"      "x86_64-linux-android"     "x86_64_linux_android"    "X86_64_LINUX_ANDROID"    "x86_64-linux-android"

echo "[sonex-ffi] Done. Libraries updated in $JNI_DIR"
