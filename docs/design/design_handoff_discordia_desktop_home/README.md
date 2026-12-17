# Handoff: Discordia desktop home, Add a server, rail and Appearance

Brief for a coding agent working unattended. Read this file once, then work through `TASKS.md` from top to bottom. Tick each box as you finish it, and keep going until every box is ticked. If a task is blocked, apply the default answer in **Open questions** below, note it in `TASKS.md`, and move on.

## Overview
This changes the desktop client (`client/`, Dioxus desktop, Tailwind classes plus the theme CSS variables). Behaviour stays the same apart from one flow change:

- **The connect screen is removed.** After identity setup the app opens the main window straight away.
- **With no servers,** the main panel shows a "Find a server" page (`1a`).
- **Joining, browsing and hosting** all start from the Add a server dialog (`1b`–`1d`).
- **The rail, guild menu, title bar and your menu** are reorganised (`2a`–`2c`, `2f`).
- **Appearance and Layout** merge into one docked panel (`2e`).

## About the design files
`Desktop Home.dc.html` is a **design reference made in HTML**, not code to copy. Open it in a browser (keep `support.js` next to it) and recreate the screens in the existing client, using its components, its icons (`features/icons.rs`), its theme variables (`themes.rs`, `accent_palette.rs`) and its i18n (`crate::i18n::text`).

Each screen has an ID such as `1b` or `2e`, and tasks refer to screens by ID. The page's three notes columns ("What's weak", "What changes", "Moved / to confirm") and the caption under each screen are part of the spec.

The mock is drawn in the Ember theme. Every colour in it maps to a theme role, so it has to work in every theme in `themes.rs`, Day included.

## Fidelity
High fidelity for layout, hierarchy, spacing, type scale and colour **roles**. The icons in the mock are Material Symbols Rounded and stand in for the app's own SVG icons in `features/icons.rs`. Use an existing icon where there is an equivalent; otherwise add one there in the same style. Striped boxes are placeholders for real images (banners, avatars, attachments).

## Hard rules (every task)
1. **No function may be removed.** Every control in the current desktop app must still exist after your change, even if it moved. The "Moved / to confirm" column says where each one went. Before closing a task, list the handlers of the component you changed (`onclick`, `oninput`, `EventHandler` props) and confirm each one is still reachable.
2. **Colour roles only.** Use the CSS variables (`var(--accent)`, `var(--panel2)`, `var(--text-muted)`, …) and never a hex value in UI code. Text and icons on an accent fill use an `on-accent` role. Add it to every theme if it doesn't exist: `#121110` in the dark themes and `#2A2320` in Day.
3. **Keyboard and screen readers.** Use real buttons and inputs. Icon-only buttons get an `aria-label`. Menus and the dialog trap focus and close on Esc. Focus is visible (`var(--accent-strong)` outline). The dialog returns focus to the control that opened it.
4. **i18n:** every new string goes through `crate::i18n::text`. Add entries to `client/locales/messages.json`: the key is the English text, the value is `[es, pt, zh, ja]`. Never size anything to English word widths: no fixed widths on text, use ellipsis or wrapping.
5. **Respect the size settings** (`ui_size.rs`: text, chat emoji, reaction emoji) in everything new.
6. **Window sizes:** everything must still work at the smallest desktop window the app allows. Dialogs cap their height and scroll their body, while the header and footer stay put.
7. Keep the existing tests passing, and add unit tests for new pure logic (code lookup state, match ranking, rail grouping).
8. Commit after each task with a message that names the screen ID.

## Design tokens (as drawn, Ember)
- **Colours (roles):** bg `#121110` · panel `#17150F` · panel2 `#1B1813` · hover `#211D18` · border `#2A2621` · edge-strong `#322C24` / border-strong `#3A342B` · text `#F2ECE3` · text-muted `#9A9287` · text-dim `#857D72` · accent `#E8933A` · accent-soft = accent at 16% · accent-strong `#F5AB5C` · success `#6DBF6A` · warn `#FFC46B` · danger `#E8776A`. The window background behind the panels is `#0A0908`, a step darker than bg: use the existing window or backdrop role.
- **Type:**
  - Display = Bricolage Grotesque. Page title 40px/800 with tracking −0.02em, dialog titles 20–22px/700, panel titles 16–18px/700.
  - Body = Space Grotesk. Rows 14–14.5px, secondary text 12–13px.
  - Mono = JetBrains Mono. Section labels 10.5px uppercase with tracking 0.1em in `text-dim`. Also used for codes, addresses and keys.
- **Radii:** panels 14px; dialogs 22px; fields and buttons 11–15px; chips 8–10px; avatars and guild tiles 12–15px (squircle).
- **Spacing:** panels float with an **8px gap** and 8px window padding. Dialog padding is 24px. Rail tiles are 44–48px.

## Open questions with defaults (apply the default; don't block)
1. **One connected server at a time.** Default: yes. Other saved servers collapse to one tile in the rail, and clicking one switches to it (`2b`). If several can be live at once, keep every capsule open.
2. **"On this computer" hosting** maps to the existing Create a server mode (`SessionMode::SelfHost`, `host.rs`, feature `selfhost`). In builds without `selfhost`, hide that card and show only "On an always-on machine".
3. **"On an always-on machine"** shows a short summary of `docs/OPS.md` › "Setting up a box" with a link to it, then a button "I've started it" that returns to `1b` with the code field focused.
4. **The dice button** in the chat header moves into the chat ⋮ menu with its current label and behaviour.
5. **"Mute server" in the guild menu** becomes "Mute guild". The behaviour is unchanged.
6. **Layout presets.** The three in the mock (Default, Focus, Members left) are placeholders. Show the existing `LAYOUT_TEMPLATES` from `features/workspace.rs` instead, with their names and hints. Keep the existing "Rearrange by hand…" / "Stop rearranging" toggle in the Layout section. `2d` shows what dragging looks like while it's on. "Reset" applies Default, as the existing code does.
7. **Rail labels.** "Messages", "New guild" and "Add server" have visible labels under the tile. Guild tiles and server chips get a tooltip with the full name (`features/tooltip.rs`).
8. **Sample data.** Purple Fox Lounge, Nostr Gamers BR, the rdv hosts, `teh-soto-17`, `203.0.113.7` and the descriptions are sample text. Use real data.

## Files
- `Desktop Home.dc.html`: all screens with their IDs (open in a browser; needs `support.js`).
- `support.js`: runtime for the design file. It lives at the root of the design project; put a copy next to `Desktop Home.dc.html`.
- `TASKS.md`: the ordered checklist to work through, with the repo files each task touches.
