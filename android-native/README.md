# android-native

The native Android client (#566): Kotlin and Compose over the Rust core (`client/`, `--no-default-features --features ffi`), reached through UniFFI and JNA. `RealCore` adapts it; `FakeCore` is sample data for previews.

| Task | Command |
|---|---|
| Core | `ANDROID_NDK_HOME=… android-native/tools/build-core.sh` (`--debug` for a debug `.so`): builds `libdiscordia.so` for `aarch64-linux-android`, generates its Kotlin into `app/build/generated/uniffi/kotlin`, copies it (and `libc++_shared.so` if it needs it) into `app/src/main/jniLibs/arm64-v8a`, and copies WebRTC's Java half from the same cargo build to `app/libs/libwebrtc.jar` (`tools/webrtc_jar.py`, checked against its `REQUIRED_WEBRTC_CLASSES`). Run it before Gradle and after any change to `client/`; no output is committed, and Gradle refuses to build without the jar |
| Type-check the Android core without an NDK | `cargo check -p discordia --no-default-features --features ffi --lib --target aarch64-linux-android` with `CC_/CXX_/AR_aarch64_linux_android` set to the host's gcc, g++ and ar and webrtc-sys's build script overridden: `--config 'target.aarch64-linux-android.webrtc_sys.rustc-link-search=[]' --config 'target.aarch64-linux-android.webrtc_sys.android_jni_exports="<file with one Java_livekit_org_webrtc_ line>"'`. It never links, so it proves only that `client/src/android.rs` and the rest of the Android-gated core compile |
| Debug APK | `gradle -p android-native :app:assembleDebug` → `app/build/outputs/apk/debug/app-debug.apk` (`com.discordia.app.debug`) |
| Release APK | `gradle -p android-native :app:assembleRelease -PversionCode=… -PversionName=…` → `app/build/outputs/apk/release/app-release-unsigned.apk`; `tools/verify_release.py` checks it, CI signs and publishes it as `Discordia-android-arm64.apk` |
| Unit tests | `gradle -p android-native :app:testDebugUnitTest` |
| Release tools | `python3 android-native/tools/test_tools.py` (`sign_release.py`, `webrtc_jar.py`) |
| Lint | `gradle -p android-native :app:lintDebug` |
| String keys | `python3 android-native/tools/check_strings.py` |
| Version | `-PversionCode=862 -PversionName=v0.1.0-pre.862` (defaults `1`, `0.1.0-dev`) |
| Push | `FIREBASE_API_KEY`, `FIREBASE_SENDER_ID`, `FIREBASE_PROJECT_ID`, `FIREBASE_APP_ID` (release) / `FIREBASE_APP_ID_DEBUG` (debug), as env vars or `-P` properties, become the string resources Firebase reads. Any missing: the build succeeds and push reports unavailable |
| Wrapper | Not committed; generate on a dev machine with `gradle wrapper --gradle-version 8.11.1`. CI pins Gradle in `setup-gradle`. |

Needs JDK 21 and an SDK with platform 35. `DiscordiaApp` loads the library with `System.loadLibrary` before JNA does (`NativeRuntime`): WebRTC's Java classes find their natives only in a library their class loader loaded. Release is unsigned: CI signs with `tools/sign_release.py` against `release-signing.sha256`. Never uninstall to test: it deletes the identities saved on the phone and the Keystore key that opens them; reinstall with `adb install -r`.

| Shared from `client/` | How |
|---|---|
| `locales/messages.json` | asset, and test resource |
| `assets/icon-1024.png` | copied to `drawable-nodpi/discordia_logo.png` at build time |
| `assets/globe-land.bin` | copied into the APK's assets at build time; tests read it through `discordia.globeLand` |
| `assets/fonts/*.woff2` | decompressed once into `app/src/main/res/font/*.ttf` (Android cannot load woff2); redo when they change |
