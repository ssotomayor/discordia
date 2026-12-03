#!/usr/bin/env bash
# Builds the Rust core for the native app (#566): libdiscordia.so without the Dioxus UI, its
# Kotlin bindings read from that same library, WebRTC's Java jar, and the copies Gradle packages.
#
#   android-native/tools/build-core.sh [--debug] [--target aarch64-linux-android]
#
# Needs ANDROID_NDK_HOME (NDK 27) and rustup's target; sets the NDK compilers when they are unset.
set -euo pipefail

target=aarch64-linux-android
profile=release
while [ $# -gt 0 ]; do
  case "$1" in
    --debug) profile=debug ;;
    --release) profile=release ;;
    --target) target="$2"; shift ;;
    *) echo "usage: $0 [--debug|--release] [--target TRIPLE]" >&2; exit 2 ;;
  esac
  shift
done

case "$target" in
  aarch64-linux-android) abi=arm64-v8a ;;
  *) echo "build-core: no Android ABI known for $target" >&2; exit 2 ;;
esac

root="$(cd "$(dirname "$0")/../.." && pwd)"
app="$root/android-native/app"
: "${ANDROID_NDK_HOME:?set ANDROID_NDK_HOME to an NDK (27.2.12479018 in CI)}"
case "$(uname -s)" in
  Linux) host=linux-x86_64 ;;
  Darwin) host=darwin-x86_64 ;;
  *) echo "build-core: unsupported host $(uname -s)" >&2; exit 2 ;;
esac
llvm="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/$host"
bin="$llvm/bin"
sysroot="$llvm/sysroot/usr/lib/$target"
# The app's minimum SDK: the NDK's API 26 compilers, as the Dioxus APK's CI job sets them.
export CC_aarch64_linux_android="${CC_aarch64_linux_android:-$bin/aarch64-linux-android26-clang}"
export CXX_aarch64_linux_android="${CXX_aarch64_linux_android:-$bin/aarch64-linux-android26-clang++}"
export AR_aarch64_linux_android="${AR_aarch64_linux_android:-$bin/llvm-ar}"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="${CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER:-$bin/aarch64-linux-android26-clang}"
export LIVEKIT_BUNDLE_SKIP=1

cd "$root"
flags=(-p discordia --no-default-features --features ffi --target "$target" --lib)
if [ "$profile" = release ]; then flags+=(--release); fi
cargo build "${flags[@]}"
library="$root/target/$target/$profile/libdiscordia.so"

bindings="$app/build/generated/uniffi/kotlin"
mkdir -p "$bindings"
cargo run -q -p uniffi-bindgen -- generate --library "$library" --language kotlin --out-dir "$bindings" --no-format

# WebRTC's Java half, which the core starts at launch (`NativeRuntime`) and calls into for every call.
python3 "$root/android-native/tools/webrtc_jar.py" "$root/target/$target/$profile/build" "$app/libs/libwebrtc.jar"

jni="$app/src/main/jniLibs/$abi"
mkdir -p "$jni"
cp "$library" "$jni/libdiscordia.so"
rm -f "$jni/libc++_shared.so"

# Every library the core needs must be the phone's own or shipped beside it.
for needed in $("$bin/llvm-readelf" -d "$library" | sed -n 's/.*(NEEDED).*\[\(.*\)\]/\1/p'); do
  if [ "$needed" = libc++_shared.so ]; then
    cp "$sysroot/libc++_shared.so" "$jni/"
  elif [ -e "$sysroot/26/$needed" ]; then
    :
  else
    echo "build-core: libdiscordia.so needs $needed, which is neither an Android system library nor packaged" >&2
    exit 1
  fi
done
echo "build-core: $jni/libdiscordia.so, $app/libs/libwebrtc.jar and $bindings"
