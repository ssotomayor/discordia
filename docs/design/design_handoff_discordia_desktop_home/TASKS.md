# Tasks: desktop home, Add a server, rail and Appearance

Work top to bottom. Tick each box when it's done and committed. Paths are relative to `client/src/` unless they say otherwise.

## 0. Groundwork
- [ ] Some of this is already in the app: the Messages tile, the server chip, the title bar's Appearance button and your menu, Search as a field, and the chat ⋮. Compare each screen with the running app, and tick what already matches before you start.
- [ ] Read `README.md` and open `Desktop Home.dc.html` in a browser. Read the three notes columns and every screen caption.
- [ ] List every control currently in `features/home.rs` (`HomeView`, `TopBar`), `features/connect.rs` (`ConnectForm`, `RendezvousList`, `BrowseTab`, `HostRow`, `ReservedNames`), `features/server_rail.rs` (`AddServerDialog`, `ServerHeader`, `OtherServer`, `AddServerButton`, `SwitchHost`) and `features/workspace.rs` (the title bar, `LayoutButton`, the Disconnect control). Write the list at the bottom of this file. It's the checklist for hard rule 1.
- [ ] Add the `on-accent` colour role to every theme in `themes.rs` if it's missing, and use it for text and icons on accent fills.

## 1. First run and adding a server
- [ ] **1a, route after identity.** In `app.rs`, after `IdentitySetupView` completes, open the workspace shell directly instead of the connect screen. Keep the saved-session auto-reconnect: if there's a last session, reconnect as today.
- [ ] **1a, Find a server page.** When no server is saved, the workspace shows only the rail and one main panel with:
  - the title "Find a server" and the intro text
  - a code field, focused on arrival
  - cards for Browse public servers and Host your own
  - the Messages note
  - a one-time hint beside the Add server tile, which never shows again once dismissed or used

  The code field uses the same submit logic as `ConnectForm` (`join_by`, `by_code`), so a code, a server name and a quic:// address all work.
- [ ] **1b, Add a server dialog.** Rebuild `AddServerDialog`:
  - title, subtitle and close button
  - the code field with the arrow submit button inside it
  - a live lookup while typing (debounced), showing "Found on N of M rendezvous servers" and the match as a selectable row
  - several matches for a name are listed, and the arrow keys move between them; Enter adds and connects
  - an "or" divider, then the Browse public servers and Host your own rows
  - no Advanced footer
  - states: looking up, no match (with a link to Browse › Rendezvous servers), rendezvous unreachable
- [ ] **1c, Browse public servers.** A view of the same dialog:
  - **Header:** back, title, the count of listed servers, a filter field, refresh and close.
  - **Left:** the server list.
    - Each row shows the name, description, Direct/Relayed, online count and coordinates.
    - Servers already saved are marked "added" and open directly.
  - **Right:** the existing `Globe`. Selecting a row lights its pin, and clicking a pin selects its row.
  - **Under the list:** a folding "Rendezvous servers · N/M reachable" section, folded by default. It holds the current `RendezvousList` behaviour: status per host, remove, and add by host or quic://.
  - **Footer:** the selected server's name, Cancel, and "Add & connect".
- [ ] **1d, Host your own.** A view of the same dialog:
  - two radio cards: "On this computer", which maps to the existing Create mode (`SessionMode::SelfHost`), and "On an always-on machine" (README open question 3)
  - the server name, using the existing name validation
  - Who can find it: "Code only" (default) or "Public list & globe"
  - a preview of the code with Copy
  - a folding "Publishing" section with the rendezvous servers to publish on (checkboxes), the address people reach (detected), the port, and the reachability note; `ReservedNames` and the IP checks move in here
  - "Keep it running in the menu bar when I close the window"
  - footer: Cancel and "Start server"
  - hide "On this computer" in builds without the `selfhost` feature
- [ ] Remove the old connect screen and the "Join a server" / "Create a server" tabs only after confirming everything on the Section 0 list for `connect.rs` and `home.rs` is reachable from `1a`–`1d`.

## 2. Main window
- [ ] **2a, floating panels.** Keep the rail, channels, chat and members as separate rounded cards: 14px radius, 8px gaps, on the darker window background. They stay in the existing `grid-layout` grid.
- [ ] **2a, title bar.** Centre: the current guild's name. Right: an **Appearance** icon button, then your avatar, name and status dot, which opens your menu (`2f`). Move the other top-right icons:
  - layout and theme → the Appearance panel (`2e`)
  - the servers icon → the Add server tile and the server menu
  - SERVER: DIRECT · IPV4 and DISCONNECT → the server menu (`2b`)
- [ ] **2a, rail.** In `features/server_rail.rs`, `features/guilds.rs` and `rail.rs`, build the rail from top to bottom:
  - **Messages tile:** labelled, with an unread badge. It replaces the DM button (`DmHomeButton`).
  - **The connected server:** a capsule with the server chip (status dot, short name, ⌄), then its guilds (keep drag-to-reorder from `guilds.rs`), then a labelled "New guild" tile.
  - **Other saved servers:** one tile each, with a grey dot when not connected. A click switches servers (`SwitchHost`).
  - **At the foot:** a labelled "Add server" tile that opens `1b`. Your avatar is no longer in the rail; it's in the title bar.
  - **Gear badges:** removed from the guild tiles. Guild settings are reached from the guild menu or by right-clicking a guild tile.
- [ ] **2a, channels panel.** Clicking the guild name opens the guild menu, so the invite icon and the dashed + beside the name go. Section headings are left-aligned. Your card puts the avatar, name and npub beside icon buttons for mute and deafen, each with an `aria-label`.
- [ ] **2a, chat header.** Keep the channel name and topic, Events with its count, and Search as a field. Pins, Saved and the dice move into a ⋮ menu. A members toggle sits at the far right.
- [ ] **2b, server menu.** Opened from the server chip. It shows:
  - the server's name
  - the connection status (Connected · Direct · IPv4 · latency) and which rendezvous server it came through
  - the invite code with Copy
  - Server settings, Your connection, New guild
  - Remove from rail
  - Disconnect, in the danger colour
- [ ] **2c, guild menu.** Rebuild the menu in `features/guilds.rs`, in groups:
  - Invite people (accent colour) and Create channel
  - Guild settings, Roles, Integrations, and Guild accent as swatches plus a custom colour (reuse `accent_palette.rs`)
  - Mute guild
  - Transfer ownership on its own, marked Owner

  Items the user has no permission for stay hidden, as today.
- [ ] **2f, your menu.** Opened from your avatar and name in the title bar. It shows your avatar, name, npub with Copy, and a status picker (Online, Away, Do not disturb, Invisible, or whatever statuses the app has). Then Edit profile, Settings, Agents, Keys & backup (recovery phrase, Drive backup, identity file). Sign out comes last, in the danger colour, and asks to confirm.
- [ ] **2d, rearranging.** While "Rearrange by hand" is on, the panel being dragged lifts (shadow plus an accent outline), drop zones show a dashed accent outline, and Esc cancels the drag. Reuse `grid-layout` drag. This task is visual only.
- [ ] **2e, Appearance panel.** Replace the `AppearancePanel` popover with a panel that docks where Members was, so the chat stays visible and changes preview live. It has no Done button; × closes it. Sections, in order:
  - **Theme:** two groups, "Discordia" (Ember, Midnight, Violet, Forest, Day) and "Editor classics" (GitHub Dark, One Dark Pro, Dracula, Ayu Mirage, Monokai Pro). Each tile is a small picture of the app in that theme, drawn from its real colours in `themes.rs`.
  - **Accent:** Theme default, swatches and a custom colour. Then "Use my accent in every guild" (the existing "Keep my accent everywhere" setting) with its one-line note.
  - **Background:** Grid, Dots, Aurora, Mesh, Sunset and None, plus "Your image" as one more tile (the existing custom image flow).
  - **Layout:** the existing `LAYOUT_TEMPLATES`, show/hide for the Channels and Members panels and the guild banner, the "Rearrange by hand…" toggle, and Reset.
  - **Text & emoji size:** folded by default, showing the three current values. It opens to the three existing sliders and Reset sizes.

## 3. Finish
- [ ] Go through the Section 0 list and confirm every control is reachable. Note where each one went.
- [ ] Check every new string has ES, PT, ZH and JA entries in `client/locales/messages.json`.
- [ ] Check every screen in Ember, Day and one editor theme. Check every screen at the smallest window size, and with text size at its maximum.
- [ ] Run the client's tests and fix anything that broke.

## Section 0 list (fill in)
