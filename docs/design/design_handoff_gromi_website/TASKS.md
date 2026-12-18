# Tasks: Gromi website redesign

Work top to bottom, in `site/`. Run `npm run build` and `npm run typecheck` before each commit. Commit after each task.

## 0. Groundwork
- [x] Read `README.md`. Open `Gromi Website.dc.html` and the current site (`npm run dev`, port 3100) side by side.
- [x] Check every number in README › "Facts that must stay true" against the code. Note any that changed, and use the code's value.
- [x] Add `lib/showcase.ts` with all the made-up data: servers, guilds, channels, people (with their sprite and name colour), messages, Mossbot's commands, the agent settings, the emoji set and the limits panel values.
- [x] Add the brand tokens from the mock as CSS variables in `globals.css`, replacing the old ones where they differ: colours, radii, the gold → peach → pink gradient on headline words.

## 1. Building blocks
- [x] `Avatar`: a sprite cropped to head and shoulders on a coloured squircle, with an optional status dot.
- [x] `AppWindow` with `Rail`, `ChannelList`, `ChatColumn`, `MemberList`, and a `compact` mode that renders only `ChatColumn` inside a phone frame (README › Mobile).
- [x] `BotCard` (Mossbot), `AgentSetupCard` (Pip), `AgentChat`, `EmojiPicker`, `LimitsPanel`.
- [x] `Fireflies`, `Peekers` (sprites standing on an element's top edge), and `Walkers` (footer).
- [x] An `InView` helper that adds `.in-view` when on screen, so animations only run while visible.

## 2. Page sections (in this order, with these anchors)
- [x] **Nav** (sticky pill) with links to Features, Agents, Hosting, FAQ and GitHub, and a Download button. Nostr and Emoji stay as page sections with their anchors, but aren't in the nav. On phones, a ☰ sheet.
- [x] **Hero** (`#top`):
  - the night-forest background (README › Hero background), with no grid
  - floating logo, then the live release pill (`LatestRelease`)
  - H1, lede, CTAs and trust items (including "In 5 languages")
  - the app replica with peekers and fireflies, and its caption
- [x] **01 Features** (`#features`): 8 cards, "One binary, three ways", and "Speaks your language" (language chips, each with its own `lang` attribute, plus five gnomes saying hello in each language).
- [x] **02 Nostr** (`#nostr`): 4 points, plus the key card (colour signature, blurred recovery phrase) and the "same key works in" list.
- [x] **03 Bots & AI agents** (`#agents`): 5 points, the agent set-up card, the agent chat, and the bot card with command chips.
- [x] **04 Emoji, stickers & sounds** (`#emoji`): number tiles, the emoji picker with 2 points, and the limits panel with 2 points.
- [x] **05 Hosting** (`#hosting`): headline, the three.js `Globe`, 3 steps with the trotting courier, the code example and the ops-guide line.
- [x] **06 FAQ** (`#faq`): 11 questions as `<details>`, keyboard accessible.
- [x] **07 Download** (`#download`): reuse `Downloads.tsx` (platform detection, live sizes and signatures) in the new card. Add the gnome lineup and the "Check a download" block.
- [x] **Footer**: brand, 3 link columns (point them at the real anchors and pages: privacy, terms, `docs/OPS.md`, releases), and the grass strip with walking gnomes and mushrooms.

## 3. Mobile and tablet
- [x] Build every row of the table in README › Mobile.
- [ ] Check at 360, 390, 768, 1024, 1280 and 1440px wide: no horizontal page scroll, nothing cut off, tap targets at least 44px.
- [x] The phone hero shows the compact chat replica, and the tablet hero shows the scaled full replica without the members panel.

## 4. Motion and accessibility
- [x] All animations from README › Motion: CSS only, paused off screen, and off under `prefers-reduced-motion`.
- [x] One `<h1>`, then the section `<h2>`s in order. Every image or replica has an `aria-label` or is `aria-hidden`. Focus is visible on every link and button.
- [x] Contrast: text 4.5:1 on its background, including the gradient headline words (check the lightest stop on the darkest background).

## 5. Finish
- [x] Open Graph image (README open question 3), page title and meta description: "Gromi · chat you actually own".
- [x] Remove components the page no longer uses, only if nothing imports them.
- [ ] `npm run build` produces `out/`. Open it with `npm run preview` and go through the page at a desktop and a phone width.
- [x] Note anything left undone or changed from the design at the bottom of this file.

## Notes

Facts checked against the code on 2026-12-18:

| Claim | Code | Result |
|---|---|---|
| 100 emoji, 48 sounds, 5.5 s, 512 KB, 160 px, 10 MB, 1–365 days, 7 by default, 2 GB | `protocol/src/lib.rs` | Unchanged. The range's 1 is `validate`'s `1..=MAX_FILE_RETENTION_DAYS`. |
| Open / Approved / Off | `AppsPolicy` | Unchanged. |
| Anthropic or OpenAI-compatible (OpenAI, OpenRouter, Ollama, vLLM, LM Studio) | `agent/src/config.rs` `Provider` | Unchanged. |
| 20 asks per member per hour, 200k tokens a day | `Limits::default` | Unchanged; the agent card shows these defaults. |
| "every budget cap is on by default … and per guild" (FAQ 06) | `guild_daily_tokens: None` | **Changed**: the per-guild cap is off by default, so FAQ 06 says it is one setting away. |
| "Every reply says which provider answered", "Answered by Ollama" under replies | no per-reply line; the profile, member list and integrations say "what it reads is sent to {provider} ({model})" | **Changed**: the copy says members are told on the agent's profile, and the replica's replies carry no "Answered by" line. |
| Claude Code, Codex, Goose, a fresh empty folder per reply | `agent/src/acp.rs` | Unchanged. |
| English, Spanish, Brazilian Portuguese, Simplified Chinese, Japanese | `messages.json` columns `es, pt, zh, ja`; README | Unchanged, 5. |
| Signpost or rendezvous (open question 1) | `messages.json` has "Signpost" | The app shipped the rename, so the site says "signpost". |
| "open source" (footer) | the repository has no LICENSE file | **Changed** to "source on GitHub". |

Mobile and tablet: every row of README › Mobile is built in `site/app/globals.css` (tablet `max-width: 1099px`, phone `max-width: 719px`). This container has no browser, so the pass at 360, 390, 768, 1024, 1280 and 1440px is left for the Mac (`npm run preview`); the checklist box stays open until then. What was checked by reading the CSS: every fixed-width picture is `width: 100%` up to its cap, the two long code strings scroll inside their boxes on phones, the hero and footer clip their own overflow, and every tap target outside running text is at least 44px tall.

Contrast, worst case per colour (WCAG ratio against the darkest ground each sits on: the sky's top `#0f0a1c`, the page, the chat, panels, the download panel): the gradient's weakest stop `#F2809A` 6.2:1 on `#2C1E31`; dim `#A48FA2` 5.3:1; muted 7.0:1; `#6FAE5E` 5.9:1; `#FFF2DD` on the wine button 5.3:1. Nothing is under 4.5:1.

Motion: `components/InView.tsx` marks the hero, every section and the footer with `.in-view` while on screen, and `[data-inview]:not(.in-view)` pauses every animation inside. The FAQ's + turns into × with a transition rather than a loop.

Open Graph image (open question 3): `site/scripts/og.mjs` draws `public/og.png` from the hero (the mark, the headline, the night forest read from the built `out/index.html`, and a corner of the replica's #general). Text is glyph paths from the bundled fonts through `fontkit`, rasterised by `@resvg/resvg-js`, both dev dependencies. Regenerate with `npm run build && npm run og`; it is not part of `npm run build`.

Removed, as nothing imported them any more (open question 4): `Spotlight`, `Tagline`, `ChatPeek`, `Glade` with its generator `scripts/glade.mjs`, `lib/glade.ts` and `public/glade.svg`. `Reveals`, `Globe`, `GlobeLoader` and `lib/land.ts` stay in use.

### Changed from the design

- **Copy that the code contradicted** (table above): no "Answered by" line under agent replies, the agent card's note and point 4 say the agent's profile tells members where their words go, FAQ 05 and 06 follow, and the footer says "source on GitHub" instead of "open source".
- **Sizes:** body text is never under 16px (the mock's 14.5–15.5px card, point and FAQ text is 16px), and every control outside running text is at least 44px tall (nav links, the release pill, the Download buttons, footer links, signature links). Inside the replica the app's own small sizes stay, since it is a picture.
- **Nav:** fixed rather than sticky, so the night sky runs behind it from the top of the page; it switches to the ☰ sheet below 720px.
- **Hero mark:** `public/gromi-mark-on-dark.svg`, the outlined mark the site already ships, rather than the mock's inline variant.
- **Avatars:** cropped to head and shoulders as TASKS asks; the mock draws the whole gnome in the tile.
- **Hosting globe:** the real three.js globe, with "Mossy Hollow · 7 online" pinned at its foot. The mock's lantern gnome and CSS dots belonged to its placeholder globe.
- **Hosting steps on phones:** the dashed line turns vertical and the trotting courier is hidden (README allows either).
- **Code strings:** the minisign command shows the whole public key and scrolls inside its box instead of ending in an ellipsis, so it can be copied.
- **Footer:** "Docker image" links to the ops guide's "Setting up a box", which covers `--docker`; column titles are not headings, so the outline stays h1 then the section h2s.
- **Replica scaling:** `components/Fit.tsx` measures the hero's width with a `ResizeObserver` to scale the window (layout only; no animation uses script).
- **Sprites:** every frame is drawn once in a shared sheet in the layout and each sprite is two `<use>`s, which took the home page from 2.9 MB to 408 KB (60 KB gzipped).
- **Made-up details kept as drawn:** Mossbot's `npub1m0ssb0t7…` has a "b", which real bech32 never contains; the limits panel's slider fills are illustrative, not proportional.

### Left undone

- The visual pass: this container has no browser, so the page has not been looked at against `Gromi Website.dc.html`, nor at 360, 390, 768, 1024, 1280 and 1440px. `npm run build` and `npm run typecheck` pass, and `npm run preview` serves `/`, `/privacy/`, `/terms/`, `/og.png` and `/install.sh`; the two open boxes above wait for that pass on a Mac.
