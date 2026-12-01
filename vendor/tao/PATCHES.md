# tao 0.34.8

Source: crates.io `tao` 0.34.8, upstream revision
`10b26c8712033af65c0721461590a57ec9549bbc`. Only Android code is changed;
every other platform compiles the upstream source.

| File | Local change |
|---|---|
| `src/platform_impl/android/mod.rs` | `MonitorHandle::size` asks `getCurrentWindowMetrics` (API 30) only on Android 11+, and `Display.getRealMetrics` below it; a failed call returns 0×0 and clears the Java exception. Backport of upstream 0.35.2 (`98aa0536`). Without it every phone below Android 11 panicked creating the first webview, although `min_sdk` is 26. |

Drop this crate when `dioxus-desktop` moves to tao ≥ 0.35.2; that move also
needs wry's newer `WryActivity` (tao 0.35/0.36 renamed the activity JNI entry points).

Licenses: `LICENSE`, `LICENSE.spdx`.
