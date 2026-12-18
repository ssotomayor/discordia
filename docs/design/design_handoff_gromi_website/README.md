# Handoff: Gromi website redesign

Brief for a coding agent working unattended. Read this file once, then work through `TASKS.md` from top to bottom. Tick each box as you finish it. If something is blocked, apply the default in **Open questions**, note it in `TASKS.md`, and move on.

## Overview
This rebuilds the landing page in `site/` (Next.js 16, React 19, static export served from `out/`) to match `Gromi Website.dc.html`. It covers:
- a new hero with a full app replica
- new sections for **Nostr**, **Bots & AI agents** and **Emoji, stickers & sounds**
- gnome animations throughout
- a **mobile layout**, which the design file doesn't draw and this brief specifies

The privacy and terms pages stay as they are, with only the shared nav and footer changing.

## About the design file
`Gromi Website.dc.html` is a **design reference made in HTML**, not code to copy. Open it in a browser with `support.js` (from the design project's root) next to it. Rebuild it in the existing site with React components and `app/globals.css`, keeping the site's conventions.

**Reuse what the site already has:**
- **Fonts:** `app/fonts/` (Fredoka, Figtree, JetBrains Mono, all bundled). Don't load Google Fonts.
- **Pixel characters:** `components/Sprite.tsx` and `lib/sprites.ts` (waver, talker, keeper, courier, smith, lantern, botto, flame), with their two-frame animation.
- **Icons:** `@phosphor-icons/react`. The mock's inline SVG icons stand in for Phosphor icons.
- **The globe:** `components/Globe.tsx` / `GlobeLoader.tsx` (three.js) for the hosting section. The mock's CSS dot globe is a placeholder.
- **Release info and downloads:** `components/LatestRelease.tsx`, `Downloads.tsx` and `lib/release.ts`. The version, date and sizes in the mock are sample values; always show the live ones.
- **The logo:** the files in `design_handoff_gromi_rebrand/gromi-logo/`. Copy the ones you need into `site/public/`.

## The app replica
Build the app windows, cards and panels as **React components fed by data** in a new `lib/showcase.ts`, not as screenshots, so they stay sharp at any size and can collapse on mobile. All the people, guilds, servers, messages and numbers in them are made up, and should stay made up:
- **Server and guilds:** server "Mossy Hollow"; guilds Toadstool Tavern, Acorn Exchange, Lantern Club, Garden Raiders, Pebble Pals and Moonlit Choir; other saved servers Fernwood and Burrow 42.
- **People:** Bramble (Elder), Juniper, Fennel and Thistle (Foragers), Old Gus (Lantern Keeper). The bot is **Mossbot**, the AI agent is **Pip**.
- **The text** is in the mock, word for word: channel names, messages, the raid report, Mossbot's commands, the agent settings, the emoji picker and the Files limits panel.

The replica is a picture, not a working app. Give it a single `role="img"` with the `aria-label` from the mock, and make its inner controls non-interactive (no buttons, no tab stops).

## Facts that must stay true
The copy for Nostr, agents and limits comes from the code. Check each number against the source before you ship, and if the code has changed, use the code's value:
- `protocol/src/lib.rs`:
  - `MAX_EMOJIS_PER_GUILD` (100)
  - `MAX_SOUNDS_PER_GUILD` (48), `MAX_SOUND_SECS` (5.5), `MAX_SOUND_BYTES` (512 KB)
  - `MAX_STICKER_SIDE` (160)
  - `MAX_GUILD_UPLOAD_BYTES` (10 MB)
  - `MAX_FILE_RETENTION_DAYS` (365), `DEFAULT_FILE_RETENTION_DAYS` (7)
  - `DEFAULT_MEDIA_MAX_BYTES` (2 GB)
  - `AppsPolicy` (Open / Approved / Off)
- `agent/src/config.rs`:
  - `Provider`: Anthropic, or anything OpenAI-compatible (OpenAI, OpenRouter, Ollama, vLLM, LM Studio)
  - `Limits`: per member per hour, daily tokens, per-guild daily tokens
  - `provider_label`: what members are told
- The language list: English, Spanish, Brazilian Portuguese, Simplified Chinese, Japanese (the `[es, pt, zh, ja]` columns of `client/locales/messages.json`, and the README). If a language has been added, add it to the card, the FAQ and the trust line.
- `agent/src/acp.rs`: coding agents (Claude Code, Codex, Goose) over the Agent Client Protocol, each reply started fresh in its own empty folder.

## Mobile (the design file shows desktop only)
Breakpoints: **desktop ≥ 1100px** as drawn, **tablet 720–1099px**, **phone < 720px**. Use fluid sizes (`clamp()`), never fixed pixel widths on content.

| Part | Tablet | Phone |
|---|---|---|
| Nav | Same pill, links may scroll horizontally | Logo, Download button, and a ☰ button that opens a full-width sheet with the links. Sticky. |
| Hero text | H1 ~64px | H1 `clamp(40px, 11vw, 56px)`, lede 17px. CTAs full width and stacked. Trust items stacked. |
| Hero app replica | Same layout scaled to fit the width (transform: scale, with a wrapper whose height follows), members panel hidden | A **phone-sized replica** instead: only the #general chat column (header, the five messages, typing hats, composer), in a 380px-wide rounded "phone" with two gnomes peeking over the top. No rail, channels or members. |
| Feature cards | 2 columns | 1 column |
| Nostr, Agents, Emoji, Hosting (text + visual side by side) | Stacked: text, then visual | Stacked. Cards are `width: 100%` up to 440px, centred. |
| Agent set-up card, bot card, emoji picker, limits panel | Fluid width | Fluid. The emoji grid wraps. Sliders keep at least 44px of tap height. |
| Number tiles (100 / 48 / 10 MB / 1–365) | 2×2 | 2×2 |
| Hosting steps | 3 columns | Stacked vertically. The dashed line becomes vertical on the left, and the trotting gnome walks down it, or is hidden. |
| Code string (`quic://…`) | Wraps | Scrolls horizontally inside its box. Never overflows the page. |
| FAQ | Heading above the list (not sticky) | Same. Question text 17px. |
| Download | Platform cards 2×2 | 1 column. The detected platform comes first. The gnome lineup shrinks or hides. |
| Footer | Brand, then 3 columns | Brand, then 2 columns. The walking gnomes stay. |

On every size: no horizontal page scroll (check at 360px wide), tap targets at least 44px, nothing that only appears on hover, and a body text size of at least 16px.

## Hero background (no grid)
The old grid background is gone. Behind the hero there is now a night forest, drawn as inline SVG (see `sky()` and `forest()` in the mock):
- **The sky:** a dark plum gradient with about 90 stars (a third of them twinkle) and a glowing moon top right.
- **Three layers of hills** with pine silhouettes, getting closer and greener towards the bottom.
- **In front:** toadstools along the nearest hill, and a mushroom house on the left with a door, a lit window and chimney smoke.

The app replica sits in this glade. The hills are anchored to the bottom and crop at the sides (`preserveAspectRatio="xMidYMax slice"`), so the forest keeps its shape on narrow screens. On phones, keep the sky and the near hill with its toadstools. The house may crop off the edge.

## Motion
- **Animations:** twinkling stars, the mushroom house's flickering window and drifting chimney smoke, gnomes bobbing and peeking, two-frame sprite animation, fireflies, the floating logo, the hopping-hat typing dots, the trotting courier on the hosting steps, gnomes walking across the footer, and the FAQ + turning into ×.
- **CSS only** (keyframes, transform and opacity). Pause animations that are off screen: an `IntersectionObserver` adds `.in-view`, and animations only run under it.
- **`prefers-reduced-motion: reduce`** turns all of it off, and sprites show their first frame.
- **Phones:** use at most 8 fireflies.

## Open questions with defaults (apply the default; don't block)
1. **"Signpost" or "rendezvous"?** The site says "signpost" only if the app has already shipped that rename (check `client/locales/messages.json` for "Signpost"). Otherwise it says "rendezvous" everywhere.
2. **Nostr apps named** (Damus, Amethyst, Primal): keep them as examples, with no logos.
3. **Open Graph image:** make a new `public/og.png` (1200×630) from the hero: logo, "Chat you actually own.", and part of the app replica. If you can't render one at build time, leave the current one and note it.
4. **Existing components the new design doesn't use** (for example `Spotlight`, `Glade`, `Tagline`): delete them only if nothing imports them, otherwise leave them.
5. **Section numbers in the eyebrows** (01–07): keep them.

## Files
- `README.md`, `TASKS.md`: this brief and the checklist.
- `Gromi Website.dc.html`: the design.
