# ndk 0.9.0

Source: crates.io `ndk` 0.9.0. Only `src/audio.rs` is changed.

| File | Local change |
|---|---|
| `src/audio.rs` | `with_voice_communication`: streams opened inside it get the voice-communication usage, speech content type and input preset (#445). Set through `dlsym`, not the crate's `api-level-28` setters, so `libdiscordia.so` still loads on API 26 and 27, where those symbols are absent. CPAL builds every AAudio stream through `open_stream`, so the client marks its call streams without CPAL changing. |

Drop this crate when CPAL can set an AAudio usage and input preset itself.
