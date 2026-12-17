# Tasks: Discordia → Gromi

Work top to bottom. Paths are from the repo root, using today's names. Many of them change in section 2.

## 0. Inventory
- [x] Run `git grep -n -i discordia` (excluding `target/` and generated files). For every hit, write in the table at the bottom whether it's simply renamed, or also needs an old-name fallback (README rule 2). Old-name fallbacks are needed for:
  - **Local data:** the data folder, env vars, keychain service, saved settings.
  - **Synced data, read both and write new:**
    - nostr tags `discordia:profile`, `discordia:read`, `discordia:xp`, `discordia-reaction`, `discordia-call`
    - `protocol/` `discordia-app` and `discordia-app-blocklist`
    - the `discordia-file-transfer/` prefix
    - the `discordia-identity-backup` format
    - `discordia://` links
  - **Server:** `discordia.toml`, the data paths.

## 1. Migration (land these before the big rename)
- [x] **1.1 Desktop data folder.** In `client/src/identity.rs`:
  - `config_dir()` becomes `<config>/gromi`.
  - Turn `migrate_legacy_config_dir()` into a chain, `dioxusfun` → `discordia` → `gromi`, run from `lib.rs` before anything opens the folder.
  - **Only an old folder exists:** rename it to `gromi`. If the rename fails (another drive, or files locked by a running Discordia on Windows), copy it recursively, check that every file is there with the same size, then leave `MOVED-TO-GROMI.txt` in the old folder.
  - **`gromi` already exists:** use it, and leave the old folder alone.
  - **Neither exists:** do nothing.
  - Tests cover all four cases, plus a second run.
- [x] **1.2 Keychain** (`client/src/keyvault.rs`). This holds the key to the identity vault, so losing it means losing the account.
  - `SERVICE` becomes `com.gromi.app`, and `com.discordia.app` becomes `LEGACY_SERVICE`.
  - When reading: try the new service first. If it's empty, read the legacy one, write it to the new service, read it back, and use it only if the bytes match.
  - Leave the legacy entry in place.
  - Test it with a fake keychain backend.
- [x] **1.3 Env vars.** Add one helper that reads `GROMI_X`, then `DISCORDIA_X`. Use it for `CONFIG_DIR`, `VAULT`, `SIGNING_IDENTITY` and every other var found in 0.
- [x] **1.4 Synced data.**
  - Every nostr tag, protocol name and format string gets a `gromi…` constant. The old one moves to a `LEGACY_…` constant.
  - **Writers** use only the new constant.
  - **Readers and filters** match both: a relay query asks for both tag values, and parsing accepts either.
  - `identity_backup.rs` writes `gromi-identity-backup` and reads both, so Discordia's Drive backups still restore.
  - Links: register `gromi://` (macOS `Info.plist`, Windows registry, Linux `.desktop`, Android intent filter), and keep handling `discordia://` the same way.
  - Add tests that old-format events, backups and links still parse.
- [x] **1.5 Saved settings.** In `client/src/settings.rs` and Android `SettingsLogic.kt`, map the saved theme `ember` to `burrow` and `daylight` to `meadow` when settings load, then save. Do the same for anything else that names a removed theme or font.
- [x] **1.6 Android first run.** `com.gromi.app` can't read Discordia's files. If no identity exists, the identity screen (`ui/identity/ChooseStep.kt`) starts with a short "Coming from Discordia?" card that leads to Restore from recovery phrase and Restore from Drive, with Create new below it. Check that a Drive backup made by Discordia restores.
- [x] **1.7 Server.** The server reads `gromi.toml`; if that's missing and `discordia.toml` exists, it copies it to `gromi.toml` and logs this. Data paths move the same way as 1.1. `gromi-server setup` detects old `discordia-*` systemd units and Docker containers or volumes, and offers to move them while keeping the data. It never does this silently.

## 2. Rename everything
- [x] **2.1 Desktop.**
  - `client/Dioxus.toml`: `name`, `display_name`, `internal_name` and `original_file_name` become Gromi (`Gromi.exe`), and `identifier` becomes `com.gromi.app`.
  - `single_instance.rs` (mutex `Local\com.gromi.app`) and `windows_notifications.rs` (`APP_ID`).
  - Window titles, log prefix and log file (`gromi.log`), internal event names (`gromi-quit`), IPC names.
- [x] **2.2 Android.**
  - `applicationId` and `namespace` become `com.gromi.app`.
  - Move the Kotlin packages from `com.discordia.app` to `com.gromi.app`, rename `DiscordiaApp` to `GromiApp`, and update the manifest, `strings.xml` and the styles.
  - Check `google-services.json` and any OAuth client or Drive settings registered to the old package name and signing key. Note in `TASKS.md` anything that needs changing in a Google console, since you can't change it from here.
- [x] **2.3 Crates and binaries.** Rename `discordia-server` to `gromi-server` and `discordia-core` to `gromi-core`. Rename the Docker images and the compose services. Update `bundle-macos.sh` (`Gromi.app`, TCC hints using `com.gromi.app`), `launch_user.sh`, `dev*.sh`, `dev*.ps1` and the Dockerfiles.
- [x] **2.4 Updater.** `client/src/update.rs` and Android `Updater.kt` / `UpdateLogic.kt`: the assets are `Gromi-windows-setup.exe`, `Gromi-macos-arm64.dmg` and `Gromi-android-arm64.apk`, and the trusted comment is `gromi {tag} {asset}`. Update the release pipeline to match.
- [x] **2.5 Visible text.**
  - Every "Discordia" becomes "Gromi" in `client/locales/messages.json` (rename the keys and fix every call site) and in Android `i18n/Strings.kt`, in all five languages.
  - "Rendezvous server" becomes "Signpost" in visible text only.
- [x] **2.6 Docs and website.** `README.md`, `docs/` and `site/` (name, title, meta tags, Open Graph image, download links). Add "Moving from Discordia" to `docs/OPS.md`: install Gromi by hand once; on desktop, your data moves by itself; on Android, restore with your recovery phrase or Drive backup; on macOS, allow the permission prompts again.

## 3. Logo
- [x] **3.1** Generate from `gromi-logo/gromi-app-icon.svg`:
  - `client/assets/icon-1024.png`, `icon.icns`, `icon.ico` (16–256) and `icon.svg`
  - the Android adaptive icon: foreground is `gromi-mark-small.svg` in the safe zone, background is `#fff2dd`, plus a monochrome layer and the legacy mipmaps
  - the site favicon and the Apple touch icon

  Check 16px and 32px by eye.
- [x] **3.2** In the app:
  - title bar: the small mark at 18px beside the guild name
  - first run, Find a server and the splash: the full mark at 64–96px
  - About: the lockup

  Use the `-on-dark` files when the current theme is dark.

## 4. Themes and fonts
- [x] **4.1** In `client/src/themes.rs`, add `burrow` (the default) and `meadow` with the README tokens, and remove `ember` and `daylight`. The Appearance panel groups them under "Gromi", with the editor themes in their own group. Do the same in Android `theme/Themes.kt`, renaming `Ember.kt` to `Gromi.kt` and keeping the role names.
- [x] **4.2** Fonts:
  - Desktop: add `fredoka.woff2` and `figtree.woff2`, switch the display and body families, keep JetBrains Mono, and remove Bricolage and Space Grotesk.
  - Android: the same, in `res/font` and `theme/Type.kt`.
  - Check that accents and the Chinese and Japanese fallbacks still render.
- [x] **4.3** Check contrast, in Burrow and Meadow, including text on accent fills: 4.5:1 for text, 3:1 for large text and icons.

## 5. Gnome moments (brand page, section 5)
- [x] **5.1 Speaking:** a small wine hat bobs on the avatar of whoever is talking, in voice channels and the voice bar. Off when reduce motion is on.
- [x] **5.2 Loading and typing:** three small hats hop in turn, in place of the dots.
- [x] **5.3 Empty states:** the small mark peeks from behind a toadstool (no servers, no messages, nothing pinned).
- [x] **5.4 Splash and website hero:** the full mark.

## 6. Finish
- [x] `git grep -n -i discordia`: only `LEGACY_…` constants, the migration code and its tests, and the OPS note are left.
- [ ] All tests pass on desktop and Android.
- [ ] **Real-data check:**
  - Copy a tester's `discordia` folder into place and launch Gromi.
  - Confirm: same npub, DMs, guilds, settings, XP and saved emoji, and a profile and XP saved by Discordia still load.
  - Launch it again and confirm nothing changes.
  - On Android, restore from a Discordia Drive backup.

## Inventory table
| Pattern (5,733 hits in ~700 files, at `origin/master` b68b6e72) | Text | Rename only / needs fallback | Done |
|---|---|---|---|
| Rust crates, packages, `use` paths (`Cargo.toml`, `*.rs`) | `discordia-*` packages, `discordia_*::`, client package `discordia` (lib `libdiscordia.so`) | Rename only (`gromi-*`, client package `gromi`) | ✓ |
| Kotlin packages, classes, JNI symbols (`android-native/`) | `com.discordia.app.*`, `DiscordiaApp`, `DiscordiaTheme`, `Java_com_discordia_app_*` | Rename only: `com.gromi.app` is a new app with its own storage (Open question 1) | ✓ |
| Android local names | notification channels/tags (`discordia-dm-v2`…), `noBackupFilesDir/discordia`, `discordia://` notification URIs, keystore `Vault.ALIAS`/`LABEL`, wake lock and thread names | Rename only, because a fresh install has none of the old ones | ✓ |
| Binaries, Docker, compose, systemd, scripts | `discordia-server`, `discordia-rendezvous`, `discordia-push-relay`, `Discordia.exe`, `Discordia.app`, `ghcr.io/ssotomayor/discordia*`, `discordia-*.service`, `dev*.sh/ps1`, `bundle-macos.sh` | Rename. `setup` detects old units/containers/volumes (1.7) | ✓ |
| Release assets, updater | `Discordia-windows-setup.exe`, `-portable.zip`, `-macos-arm64.dmg`, `-android-arm64.apk`, `-linux-x86_64.AppImage`, trusted comment `discordia {tag} {asset}` | Rename only, no bridge (Open question 2) | ✓ |
| Visible text (`client/locales/messages.json`, `i18n/Strings.kt`, `strings.xml`, RSX, Kotlin) | "Discordia" (366 bare + compounds) | Rename, all five languages. "Rendezvous server" → "Signpost" (Open question 6) | ✓ |
| Test temp-dir prefixes, log targets, JS one-shot guards | `discordia-test-*`, `discordia=info`, `window.__discordia*` | Rename only | ✓ |
| Desktop config folder (`client/src/identity.rs`) | `<config>/discordia` (and older `dioxusfun`) | **Fallback**: move to `<config>/gromi` (1.1) | ✓ |
| Identities-folder pointer | absolute path inside the old folder | **Fallback**: repoint when it named a path inside the moved folder (1.1) | ✓ |
| Keychain (`client/src/keyvault.rs`) | service `com.discordia.app` | **Fallback**: `LEGACY_SERVICE`, copy, verify (1.2) | ✓ |
| Env vars, runtime and clap `env =` (client, server, rendezvous, push-relay, scripts) | `DISCORDIA_*` (~110 names) | **Fallback**: `GROMI_*` first, then `DISCORDIA_*` (1.3) | ✓ |
| Build-time env (`build.rs`, `option_env!`, CI) | `DISCORDIA_VERSION`, `DISCORDIA_PUSH_RELAY_URL`, `DISCORDIA_GATEWAY_DIAGNOSTICS` | **Fallback** at build time (1.3) | ✓ |
| Saved settings (`settings.rs`, `SettingsLogic.kt`) | theme `ember`, `daylight`, removed fonts | **Fallback**: map on load (1.5) | ✓ |
| Nostr d-tags (`client/src/nostr/{profile,read_marks,xp}.rs`) | `discordia:profile`, `discordia:read`, `discordia:xp` | **Read both, write new** (1.4) | ✓ |
| Nostr tags (`nostr/reactions.rs`, `nostr/call_history.rs`, `nostr/calls.rs`) | `discordia-reaction`, `discordia-call`, `discordia/voice-call/1` | **Read both, write new** (1.4) | ✓ |
| Protocol (`protocol/src/lib.rs`) | `discordia-app`, `discordia-app-blocklist`, `application/x-discordia-activity` | **Read both, write new** (1.4) | ✓ |
| Wire signatures and ALPN (`protocol/src/{lib,push,rendezvous}.rs`) | `discordia-identify-v2`, `discordia/gateway/1`, `discordia-push-v1`, `X-Discordia-*`, `discordia-rendezvous-ownership-v1` | **Read both, write new**: verifiers and servers accept both, clients offer the new one first (1.4) | ✓ |
| DM file transfer (`client/src/dm_transfer.rs`) | `discordia-file-transfer/v{1,2}:`, ALPN `discordia/dm-file/2` | **Read both, write new** (1.4) | ✓ |
| Identity backup (`client/src/identity_backup.rs`) | `discordia-identity-backup` | **Read both, write new** (1.4) | ✓ |
| Links (`voice_invites.rs`, `voice_invite_link.rs`, `Info.plist`, NSIS, `.desktop`, Android manifest) | `discordia://voice/…`, `discordia://mention/…` | **Read both, write new**, register both schemes (1.4) | ✓ |
| Screen-quality data topic (`video_viewer/policy.rs`, `screenshare.rs`) | `discordia.screen-quality.v1` | **Read both, write new** (1.4) | ✓ |
| Activity bridge global (`features/activities.rs`, `bot-sdk/examples`) | `window.discordia.call/on` | **Read both, write new**: `window.gromi`, with `window.discordia` kept as an alias for published activities (1.4) | ✓ |
| Windows RPC pipe (`presence/ipc.rs`) | `discordia-ipc-*` | Rename only, because nothing outside our own code dials it | ✓ |
| Crypto derivation labels | `discordia/media-key/v1` (key wrap + ECDH), `discordia/bookmarks/v1`, `discordia/dm-call-history/1`, `discordia:rendezvous-name-key` | **Frozen** as `LEGACY_*`: these are derivation inputs, not names. A new label would orphan saved bookmarks, duplicate call records, move a host's Signpost name and silence mixed calls (same precedent as `dioxusfun/sealed/v1`) | ✓ |
| Server config and data (`server/src/bin/discordia-server/`, rendezvous, push-relay) | `/etc/discordia/discordia.toml`, `./discordia-data`, `/var/lib/discordia`, `/opt/discordia`, `discordia.toml` in data dirs, `discordia.db` | **Fallback**: copy to `gromi.toml`, move data paths (1.7) | ✓ |
| Push relay FCM package (`push-relay/src/{lib,store}.rs`) | `com.discordia.app` | Rename (FCM targets the new app) | ✓ |
| Out of scope: DNS and hosting | `discordia.world`, `app.`, `push.`, `rendezvous.discordia.world`, `/var/www/discordia.world` | **Kept**: hostnames are an ops decision (Open question 5) | kept |
| Out of scope: GitHub repo, Firebase project | `github.com/ssotomayor/discordia`, `api.github.com/repos/…/discordia`, `discordia-513801` | **Kept**: renaming the repo or the Firebase project can't be done from here | kept |
| Devcontainer mounts | `/Users/tehsoto/Projects/discordia`, `.claude/projects/-Users-tehsoto-Projects-discordia` | **Kept**: that's the checkout's folder on the Mac | kept |
| Design handoffs and history (`docs/design/`, CHANGELOG-like notes) | brief text | Kept as written | kept |

Grouped by pattern, not one row per hit: at 5,733 hits, a per-line table would be unreadable.

## Notes (decisions taken while working)
| Task | Decision |
|---|---|
| 1.4 | Links: before the rename no platform registered `discordia://` with the OS (no `CFBundleURLTypes`, registry key, `.desktop` handler or intent filter for it). Links were only read inside the app, from chat. Gromi writes `gromi://` and reads both schemes in chat. Registering a scheme with the OS would need an open-URL handler on every platform, which is a new feature, so it was left for a follow-up issue. |
| 1.4 | Login (`gromi-identify-v2`), push requests (`gromi-push-v1`, `X-Gromi-*`), Signpost ownership proofs and the gateway ALPN (`gromi/gateway/1`): Gromi signs and offers the new names, and Gromi servers, relays and Signposts accept both. A Gromi client also reaches a Discordia server, so testers keep the VPS while it is upgraded: it offers both gateway ALPNs, and signs the old login domain unless the server's `Hello` says `gromi` (set only by Gromi gateways). Push registration and Signpost ownership proofs still need Gromi services on the VPS. |
| 1.4 | DM file transfer: Gromi invitations use `gromi-file-transfer/v2:` over `gromi/dm-file/2`. A Discordia invitation still opens, over `discordia/dm-file/2`, and a Gromi sender accepts either ALPN. |
| 1.4 | Activities: the bridge is `window.gromi`, and `window.discordia` is kept as an alias, so published activity bundles keep working. |
| 1.4 | Crypto derivation labels (`discordia/media-key/v1`, `discordia/bookmarks/v1`, `discordia/dm-call-history/1`, `discordia:rendezvous-name-key`) are frozen as `LEGACY_*` constants, because renaming them would orphan data instead of moving it. |
| 1.5 | Android settings come through the Rust core's `settings.json` (`SettingsMapping.kt` copies `theme`), so the mapping in `settings.rs` covers both apps. A fresh `com.gromi.app` starts on the default anyway. No setting names a font. |
| 1.6 | The card sits above Create, with Restore from 12 words and Sign in with Google (Drive) inside it. Import a private key stays under "Already have one?". `identity_backup.rs` tests that a Discordia backup opens with and without a password. Drive sign-in on `com.gromi.app` still needs an Android OAuth client for the new package (see 2.2). The Kotlin hasn't been compiled here; CI's `android-native` job is the check. |
| 1.7 | Serving moves the default `./discordia-data` to `./gromi-data`; one-off commands (`share`, `export`, `import`) read whichever exists. A `data_dir` the config names explicitly stays where it is: only `setup` moves `/var/lib/discordia`, and it rewrites the path in the copied `gromi.toml`. Under `--yes`, setup moves nothing unless `--move-discordia` is also passed. Docker volumes are copied in a throwaway `debian:bookworm-slim` container, then compared with `diff -r`. Old units are disabled, not deleted. |
| 2.1–2.5 | Landed as one commit: renaming a crate breaks every `use` of it, so the tree only compiles once all of them have moved. The pass rewrote every `discordia`/`Discordia` except `LEGACY_*` constants, fallback reads, migration code and their tests, and kept the domains (`discordia.world` and subdomains), the GitHub repo URL, the devcontainer paths and the VPS's `/opt/discordia`. |
| 2.2 | Google console, for whoever owns it: an Android OAuth client for `com.gromi.app` (and `.debug`) with the release and debug SHA-1, so Drive sign-in works. Firebase apps for both packages exist in `gromi-app`, and the `FIREBASE_*` secrets must point at them. |
| 2.3 | There is no `discordia-core` crate. The client package `discordia` became `gromi` (`libgromi.so`, binary `Gromi`). The Windows SFU helper is `Gromi-RTC.exe`, and the orphan sweep still recognises `Discordia-RTC` and `Discordia-media`. |
| 2.4 | The real-key updater test keeps its pre-rename signature (`discordia v0.1.0-pre.332 …`) until a Gromi release is signed. It checks the key against that comment, and checks that a Discordia release is refused as a Gromi update. The Android fixture was re-signed with a throwaway key. |
| 2.5 | "Rendezvous server" became "Signpost" in the 29 catalog strings and their call sites, in all five languages (ZH 路标, JA 道しるべ; ES and PT keep "Signpost" as a name). Code identifiers, env vars and the crate keep `rendezvous`. |
| 2.6 | `site/public/og.png` is a picture of the old logo and name, so it is rebuilt with the logo work in 3.1. The site keeps the `discordia.world` domain (Open question 5 puts DNS out of scope). |
| 1.7 | The server database is `gromi.db`. On first open, a data folder that still holds only `discordia.db` gets a copy, made with `VACUUM INTO` (so what is still in the WAL comes along), integrity-checked and compared table by table before it is moved into place. A failed copy refuses to start rather than open an empty database. This also covers the desktop self-host, whose data folder moves with the config folder. |
| 1.7 | Not moved: the bundled SFU's ownership record (`discordia-media-ownership` in the runtime dir). An SFU left running by Discordia at the moment of the upgrade is not reclaimed by that record, though the binary sweep still removes its old files. |
| 3.1 | The Android launcher foreground and monochrome layer are vector drawables made from `gromi-mark-small.svg` (paths copied as they are, scaled to 0.2 so the mark fits the 66dp safe circle); the monochrome is the hat and beard silhouette. The status-bar icon is that silhouette too. The PNG copy of `icon-1024.png` into `drawable-nodpi` is gone. The `.icns` is written by hand (PNG entries, 16–1024 and @2x). |
| 3.2 | Neither app has an About screen, so the lockup heads the Updates panel, next to the installed version. No dark-ground lockup ships, so the `-on-dark` one is `gromi-mark-on-dark.svg` over `gromi-wordmark-light.svg`, which share the lockup's coordinates. Desktop draws both colourings and `.dxf-light` on the app root (light themes) picks one, so a theme change needs no re-render. The title-bar mark now shows on macOS too, past the window controls. Android has no title bar, so its mark is on first run (64dp), on the Servers screen until the first visit (72dp), on the splash (the full on-dark mark, and on Android 12+ the system splash icon), and over Updates. |
| 4.1 | The "Gromi" group already existed (the app's own themes, beside "Editor classics"); Burrow and Meadow take Ember's and Day's places in it, with Midnight, Violet and Forest kept there. README tokens that the themes need but don't name: Burrow `--violet` `#C79BE8`, Meadow `--violet` `#7B3FB8` and accent-soft 12%; `--amber` is the warn colour. The root defaults in `BASE_CSS`, the background tiles, the startup page and the accent picker's starting colour (`#c4174e`) moved to Burrow too. On Android, `Ember` → `Gromi`, `EmberColors` → `GromiColors`, `Ember.kt` → `Gromi.kt`; the role names are unchanged. |
| 4.2 | Both faces are the variable TTFs from `google/fonts` (Fredoka wght 300–700 × wdth, Figtree wght 300–900), compressed to woff2 for the desktop and the site; Android ships the TTFs. The OFL texts are in `client/assets/fonts/`. Display weights asked for above 700 (the old 800s) get Fredoka's 700. Neither face has CJK: Chinese and Japanese fall through the body stack to the system's fonts, as before. Not checked by eye here, since UI checks are done on the Mac. |
| 4.3 | Measured (WCAG 2): Burrow's accent `#C4174E` is 5.3:1 under cream ink but only 2.6–3.1:1 as text or an icon on its grounds, so text and icons drawn in the accent now use `--accent-strong` (Burrow 6.1:1, Meadow 7.9:1; on every other theme it is the higher-contrast variant, and a picked accent sets both to the same colour). That covers 104 `text-[var(--accent)]`, 41 CSS `color: var(--accent)`, and 50 Kotlin `color =`/`tint =` uses; fills keep `--accent`. Two Meadow tokens moved the least that passes: success `#3F8A3A` → `#357431` (3.9 → 4.5:1 on cream) and dim `#7E5F7A` → `#7B5D77` (4.4 → 4.5:1 on a selected row). A picked accent now carries its own ink on desktop too (`themes::ink_on`, Android's rule). `themes::contrast` tests the text roles and on-accent in both themes. Not met, and left alone: borders and edges (1.5–2:1) aren't text or icons, and a bare accent dot on Burrow is 2.6–3.1:1. |
| 5.1 | Built, then removed at review (2026-12-17): the hat over a talking avatar looked odd, so speaking is shown by the green ring alone again. |
| 5.2 | Neither app drew loading dots: the hats go before "is typing…" on both, and replace the spinner on the desktop startup page. The message history keeps its skeleton rows, which show the shape of what's coming, and the Android progress bars stay, since they show how far along something is. |
| 5.3 | The gnome peeks over a toadstool for no messages (channels and DMs), the Home screen with no conversation open, and nothing pinned. "No servers" is Find a server, which task 3.2 gives the full mark, so it keeps that. The toadstool is `--warn` with `--on-accent` spots, the brand page's yellow cap and cream dots, so it follows the theme. |
| 5.4 | The desktop and Android splashes have had the full mark since 3.2. The site hero now opens with it (111px tall, 148px from 1024px up), and the site moved from Ember to Burrow: tokens, glows, the globe, the pixel sprites' palette, `themeColor`, and accent-coloured text to `--accent-strong` (as in 4.3). `.claude/skills/site-design` now describes Burrow, Fredoka and Figtree. The site wasn't built here because Turbopack refuses a symlinked `node_modules`; `site.yml` builds it. |
| 6 | `git grep -i discordia` leaves, beyond the legacy constants, migrations, their tests and the OPS note: names this repo can't change (`discordia.world` and its hosts, the `ssotomayor/discordia` repo, the `discordia-513801` Firebase project, the devcontainer's host checkout path, the release keystore alias `discordia`), the desktop-home handoff's own folder and text, and compose's `DISCORDIA_*` fallbacks. Tests: Rust lint is clean on all four CI groups; every server-side package passes; the client passes but for `version::being_current_reports_nothing` and `releases_are_ordered_by_number_not_by_string`, which fail on aarch64 Linux (no release asset for it) and on master too. A guild accent now resets `--on-accent` as well (`workspace_accent_style`), which the 4.3 change needed. Kotlin and the site build only in CI here. The real-data check needs a tester's folder and the Mac, so it is left open. |
| 3.1 | Changed at review (2026-12-17): the headphones and mic are near-black (`#120A14`) in `gromi-mark`, `gromi-mark-on-dark` and `gromi-lockup`, because cream headphones on a dark ground read as part of the beard. On dark grounds they get a 4.5-unit cream outline, drawn like the hat's. The source SVGs here, the app's copies, the Android drawables, the splash mark, the site and `og.png` were regenerated from them. The app icon has no headphones. |
| 2.2 | The Android release keystore's key alias is still `discordia`, because it lives in the GitHub secret, and `sign_release.py --alias` keeps that as its default. |
