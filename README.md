# Gromi

[![CI](https://github.com/ssotomayor/gromi/actions/workflows/ci.yml/badge.svg)](https://github.com/ssotomayor/gromi/actions/workflows/ci.yml)

A self-hostable Discord alternative where **your keypair is your account**. No
signup, no password, no e-mail: identity is a Nostr (BIP-340 secp256k1 Schnorr)
keypair you hold, so the same identity works on every instance and no operator
can take it from you.

Text and voice channels, guilds with roles and moderation, screen sharing with
system audio, cameras, bots, and DMs that no server can read. Rust workspace,
native desktop client.

The interface supports English, Spanish, Brazilian Portuguese, Simplified Chinese and Japanese. It
follows the system language by default; change it on the identity screen, in
Appearance, or in Settings → Language. The choice is saved on this computer.

> **Pre-release.** Persistence, moderation, voice, screen sharing, bots and
> guild export/import work and are covered by the suite. No web client, no
> hosted instance. The open issues are the honest list.

## What is actually yours

| | Who holds it |
|---|---|
| Identity | you — a keypair, importable as `nsec`, revocable by nobody |
| DMs | your key. NIP-17 gift wraps on Nostr relays, NIP-44 encrypted, never through the gateway. They follow you to another instance or any Nostr client. |
| Guild data | whoever runs the server. `export`/`import` moves it with pubkeys intact. |

Self-hosted is not decentralised, and the project is deliberate about that: the
decentralisation is portable identity plus independent instances. A community's
data is centralised with its operator by design.

## Quick start

```bash
cargo install dioxus-cli
dx serve --package gromi --features devtools     # then: Create a server → Launch
```

That spawns a gateway and a bundled LiveKit in-process — you are the operator of
your own Lobby, and friends join with a code that does not show your IP. Data
lands in `<config dir>/gromi/host-data/`.

A server or rendezvous on a Linux VPS:

```bash
curl -fsSL https://usegromi.xyz/install.sh | sh
```

Everything else about running one, and guild migration: `docs/OPS.md`.

## Build and test

Rust 1.91 or newer is required by Iroh.

```bash
cargo build --workspace
cargo test --workspace                  # must stay green and headless
cargo test -p gromi -- --ignored    # platform paths (SFU, audio device, screen grant)
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
```

Add `--features devtools` to client builds for Dioxus hot reload and developer
tools. Normal builds retain application logging and the Diagnostics panel.
Desktop dependency patches are recorded in `vendor/dioxus-desktop/PATCHES.md`,
and Android's call-audio patch to `ndk` in `vendor/ndk/PATCHES.md`.
The Android app is `android-native/`, Kotlin over the headless core; building it:
`android-native/README.md`.
The shared image policy and progressive viewer are described in
[docs/UNIFIED_IMAGE_POLICY.md](docs/UNIFIED_IMAGE_POLICY.md).

The opt-in `human_speech_audit` test needs `GROMI_SPEECH_FIXTURES` pointing to
a directory with `female.wav` and `male.wav`: Open Speech Repository recordings
[`OSR_us_000_0010_8k.wav` and `OSR_us_000_0030_8k.wav`](https://www.voiptroubleshooter.com/open_speech/american.html).
Run `cargo test -p gromi --bin Gromi human_speech_audit -- --ignored --nocapture`.
It writes listening comparisons beside the fixtures; 8 kHz sources test speech
retention, not full-band fidelity. Set `GROMI_SPEECH_CASE` to a printed case
name to repeat one configuration.

First run is slow: `server/` fetches or builds `livekit-server` once (macOS
builds from source, needs Go 1.26 or newer). `LIVEKIT_BUNDLE_SKIP=1` opts out.

Windows x64 NVENC builds need the CUDA Toolkit driver headers and `cuda.lib`,
with `CUDA_PATH` pointing to the toolkit root (tested with 12.4).
CI installs these dependencies; end users only need a compatible NVIDIA driver.
Windows also discovers hardware H.264 encoders through Media Foundation,
including AMD driver encoders, without extra build dependencies. Automatic
prefers NVENC, then a Windows hardware encoder, with software as fallback.
The share dialog selects Automatic (GPU preferred), GPU, or CPU; GPU requires
H.264 and reports unavailable hardware or a detected software fallback.

```powershell
$env:GROMI_TEST_REQUIRE_NVENC = '1'
$env:GROMI_LIVEKIT_PORT = '17880'
cargo test -p gromi --bin Gromi native_screen_codecs_reach_a_real_decoder -- --ignored --nocapture
```

To validate an AMD hardware encoder with that test, replace
`GROMI_TEST_REQUIRE_NVENC` with `GROMI_TEST_REQUIRE_MF=1`, set
`LIVEKIT_PREFERRED_HW_ENCODER=mediafoundation` and `GROMI_MF_ENCODER_FILTER=AMD`.

`devcontainer up --workspace-folder .` builds a Linux container that can do all
of the above except run the client — `docs/OPS.md`.

On macOS `dx serve` cannot relax App Transport Security for the webview, so
screen share and camera reach no self-hosted SFU under it; `cargo run` and the
bundle both carry the `Info.plist` that does.

Packaging the macOS app needs a signing identity, or macOS treats every build
as a new app and re-asks for the screen, mic and camera grants. It is
per-developer, so it is passed in rather than committed to `Dioxus.toml`:

```bash
GROMI_SIGNING_IDENTITY="Apple Development: You (TEAMID)" ./bundle-macos.sh
security find-identity -v -p codesigning   # lists candidates
```

## Publishing builds

A pre-release is published by hand: **Actions → CI → Run workflow** on
`master` (or `main`).

| Scope | Publishes |
|---|---|
| `changed` (default) | the downloads affected since the last pre-release |
| `all` | all seven downloads and all three container images |

A push to `master` publishes no download; it only rebuilds the container
images its changes affect. The **Select release targets** job lists what a run
publishes in the CI summary. Each download has its own latest signed version.
Match its signature to the same release. The Linux installer uses `jq` to find
the latest signed server. The separate Windows build workflow only bundles the
Windows client.

The selection rules live in `scripts/release-plan.cjs`. A `changed` run
compares against the last published pre-release; a push tracks Docker changes
since the last successful CI push. Android-only changes produce an APK. Desktop builds
embed the server, so server library changes also rebuild both desktop clients.
Protocol, workspace and unclassified build changes trigger a full release.
Documentation and website changes alone need no application release.

## Verifying a download

Every artifact ships a `.minisig` signed by CI, against
`release-signing.pub` in this repo.

```bash
minisign -Vm Gromi-windows-setup.exe -p release-signing.pub
```

The trusted comment names the tag and filename and is covered by the signature,
and the in-app updater refuses a signature whose comment names another release
or file, so one cannot be lifted onto another release's artifact. This says the
file is the one CI built, unmodified — it is **not** an OS signature, so
SmartScreen and Gatekeeper still warn on first launch (entries 9, 10). The
macOS bundle is ad-hoc sealed, not notarized: after the first refused launch,
System Settings → Privacy & Security → Open Anyway.

Maintainers: `minisign -G -W -p release-signing.pub -s minisign.key`, commit the
`.pub`, put the key's contents in the `MINISIGN_SECRET_KEY` secret, delete the
local copy. It is recoverable only by rotating, and rotation has a bootstrap
problem — a new public key travels in an update the old key signs.

## Contributing

Fork, branch, PR. Keep `cargo test --workspace`, clippy `-D warnings` and
`cargo fmt --all --check` green. Read `CLAUDE.md` first — it is the orientation
and its rules are binding, including the one on comments. Deferred work goes in a GitHub issue.
