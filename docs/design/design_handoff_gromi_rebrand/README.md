# Handoff: Discordia → Gromi rebrand

Brief for a coding agent working unattended. Read this file once, then work through `TASKS.md` from top to bottom. Tick each box as you finish it. If a task is blocked, apply the default in **Open questions**, note it in `TASKS.md`, and move on.

## Overview
The app is renamed from **Discordia** to **Gromi**, everywhere:
- app names, bundle and package IDs, binaries, folders, env vars
- protocol tags and link schemes
- the website

It also gets a gnome identity: a new logo, two new themes, new fonts and a few small gnome moments. This touches the desktop client (`client/`, Dioxus), Android (`android-native/`), the server and its setup tool, `protocol/`, `nostr/`, the scripts and `site/`.

Testers already have data under Discordia names. On first launch, Gromi looks for that data and moves it to the Gromi location. **No tester may lose their identity, keys, DMs, settings or XP.**

Layout changes are a separate handoff, `design_handoff_discordia_desktop_home/`. This one covers name, logo, colours, fonts and the gnome moments.

## Design files
- `Gromi Brand.dc.html`: the brand page, with the logo at every size, colours, type, two recoloured app screens and the gnome moments. Open it in a browser with `support.js` from the design project's root next to it.
- `gromi-logo/`: the final SVGs. Use these files as they are; don't redraw them.

| File | Use |
|---|---|
| `gromi-mark.svg` | Full mark with headset. 48px and up: splash, first run, website. |
| `gromi-mark-small.svg` | No headset. 32px and below: title bar, tabs, favicons, notifications. |
| `gromi-mark-on-dark.svg`, `gromi-mark-small-on-dark.svg` | The same two marks for dark backgrounds. |
| `gromi-wordmark.svg`, `gromi-wordmark-light.svg` | The name in plum, and in cream for dark backgrounds. |
| `gromi-lockup.svg` | Mark over the name. Website and About. |
| `gromi-app-icon.svg` | 1024 master app icon. Source for `.icns`, `.ico`, PNGs and the Android launcher. |

## Rules (every task)
1. **Rename everything.** Every `discordia` / `Discordia` / `DISCORDIA` becomes `gromi` / `Gromi` / `GROMI`, including IDs (`com.discordia.app` becomes `com.gromi.app`), Kotlin packages, crate and binary names, env vars, file names and protocol tags. The exceptions are the read-old fallbacks in rule 2.
2. **Read the old, write the new.** Wherever Gromi finds something stored under the old name, it reads it, moves it to the new name, and from then on writes only the new name:
   - **Local:** folders, keychain entries, settings and env vars.
   - **Synced data** (nostr events, backups, links): no move is possible. Gromi writes only `gromi…`, and keeps reading `discordia…` as a fallback, so data saved before the rename still loads.
3. **Migrations are safe.** Copy, then verify, then switch. Leave the old data where it was, with a `MOVED-TO-GROMI.txt` note in old folders. Running a migration twice changes nothing. Each one logs a line and has a unit test (temporary folders, a fake keychain).
4. **Visible strings** go through i18n, with ES, PT, ZH and JA. Desktop: `client/locales/messages.json`, where the key is the English text. Android: `i18n/Strings.kt`.
5. **Colours as roles only,** through the theme variables. Never use hex in UI code.
6. Keep the tests passing, renamed where needed. Commit after each task, with the task number in the message.

## Brand tokens
- **Logo colours:** wine `#a70638`, plum ink `#370d37`, nose `#ffbd97`, beard `#ffffff`, paper `#fff2dd`.
- **Burrow (dark, replaces Ember, default):**
  - bg `#1C1220` · bg2 `#2A1D2F` · panel `#241828` · panel2 `#2C1E31` · edge `#33243A` / `#46334D`
  - border `#3A2A40` / `#55405C`
  - text `#FFF2DD` · muted `#BBA8B8` · dim `#A48FA2`
  - accent `#C4174E` · accent-strong `#F2809A` · accent-soft = accent at 16% · on-accent `#FFF2DD`
  - success / up `#6FAE5E` · warn `#F2C14E` · danger `#FF8A7D` · window `#120A14`
- **Meadow (light, replaces Daylight):**
  - bg `#FFF2DD` · bg2 / panel `#FFFFFF` · panel2 `#FFF8EC` · edge `#F0DFC6` / `#DDC9AE`
  - border `#EAD9C0` / `#CBB497`
  - text `#370D37` · muted `#734F70` · dim `#7E5F7A`
  - accent `#A70638` · accent-strong `#8A042E` · on-accent `#FFF2DD`
  - success `#3F8A3A` · warn `#8F5B00` · danger `#B3261E` · window `#EDDCC2`
- **Fonts:**
  - Display: **Fredoka** 500–700, replacing Bricolage Grotesque.
  - Body: **Figtree** 400–700, replacing Space Grotesk.
  - Mono: **JetBrains Mono**, unchanged.

  Both new fonts are OFL, so bundle them.

## Open questions with defaults (apply the default; don't block)
1. **Android can't move the old data.** `com.gromi.app` is a new app, and Android won't let it read `com.discordia.app`'s private files. Default: on first run, if no identity exists, the identity screen leads with "Coming from Discordia?" and the two ways in: the recovery phrase, or the Drive backup. Drive backups made by Discordia must restore (task 1.4). Settings and local caches on Android start fresh; that's acceptable for testers.
2. **Updating to the first Gromi release.** Old installs look for `Discordia-…` assets, so they won't find Gromi. Default: no bridge release. Testers install Gromi by hand once, and `docs/OPS.md` gets a short "Moving from Discordia" note with the steps for each platform. From then on the updater uses `Gromi-…` assets and the `gromi {tag} {asset}` signature comment.
3. **macOS permissions.** The new bundle ID means mic, camera and screen recording are asked for again on first use, and macOS may ask once to let Gromi read the old keychain entry. That's expected. Mention it in the OPS note.
4. **Mixed versions.** Until every tester has switched, Discordia clients won't see data Gromi writes under `gromi…` tags (profiles, XP, read marks, reactions, calls, app manifests), and won't open `gromi://` links. Default: accept it, and ask testers to switch on the same day.
5. **Server.**
   - It reads `gromi.toml`, falling back to `discordia.toml` (copied to the new name on first start).
   - Data paths move the same way as the client's.
   - `gromi-server setup` detects old `discordia-*` systemd units and Docker containers or volumes, and offers to move them to the new names. It never does this silently.
   - Rendezvous hostnames are DNS: changing them is an ops decision, outside this task.
6. **"Rendezvous server" becomes "Signpost"** in visible text only. Code, protocol and config keys keep "rendezvous".

## Files
- `README.md`, `TASKS.md`: this brief and the checklist.
- `Gromi Brand.dc.html`: the brand page.
- `gromi-logo/*.svg`: the logo files.
