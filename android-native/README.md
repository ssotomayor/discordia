# android-native

The native Android client (#566): Kotlin and Compose over the Rust core, which does not exist yet — debug builds run on `FakeCore`.

| Task | Command |
|---|---|
| Debug APK | `gradle -p android-native :app:assembleDebug` → `app/build/outputs/apk/debug/app-debug.apk` (`com.discordia.app.debug`) |
| Unit tests | `gradle -p android-native :app:testDebugUnitTest` |
| Lint | `gradle -p android-native :app:lintDebug` |
| String keys | `python3 android-native/tools/check_strings.py` |
| Version | `-PversionCode=862 -PversionName=v0.1.0-pre.862` (defaults `1`, `0.1.0-dev`) |
| Push | `FIREBASE_API_KEY`, `FIREBASE_SENDER_ID`, `FIREBASE_PROJECT_ID`, `FIREBASE_APP_ID` (release) / `FIREBASE_APP_ID_DEBUG` (debug), as env vars or `-P` properties, become the string resources Firebase reads. Any missing: the build succeeds and push reports unavailable |
| Wrapper | Not committed; generate on a dev machine with `gradle wrapper --gradle-version 8.11.1`. CI pins Gradle in `setup-gradle`. |

Needs JDK 21 and an SDK with platform 35. Release is unsigned: CI signs with `scripts/sign-android.py`, as for the Dioxus APK.

| Shared from `client/` | How |
|---|---|
| `locales/messages.json` | asset, and test resource |
| `android/res`, `android/debug/res` | resource source sets |
| `assets/icon-1024.png` | copied to `drawable-nodpi/discordia_logo.png` at build time |
| `assets/globe-land.bin` | copied into the APK's assets at build time; tests read it through `discordia.globeLand` |
| `assets/fonts/*.woff2` | decompressed once into `app/src/main/res/font/*.ttf` (Android cannot load woff2); redo when they change |
