# Tasks: desktop home, Add a server, rail and Appearance

Work top to bottom. Tick each box when it's done and committed. Paths are relative to `client/src/` unless they say otherwise.

## 0. Groundwork
- [x] Some of this is already in the app: the Messages tile, the server chip, the title bar's Appearance button and your menu, Search as a field, and the chat ⋮. Compare each screen with the running app, and tick what already matches before you start.
- [x] Read `README.md` and open `Desktop Home.dc.html` in a browser. Read the three notes columns and every screen caption.
- [x] List every control currently in `features/home.rs` (`HomeView`, `TopBar`), `features/connect.rs` (`ConnectForm`, `RendezvousList`, `BrowseTab`, `HostRow`, `ReservedNames`), `features/server_rail.rs` (`AddServerDialog`, `ServerHeader`, `OtherServer`, `AddServerButton`, `SwitchHost`) and `features/workspace.rs` (the title bar, `LayoutButton`, the Disconnect control). Write the list at the bottom of this file. It's the checklist for hard rule 1.
- [x] Add the `on-accent` colour role to every theme in `themes.rs` if it's missing, and use it for text and icons on accent fills.

> **Checked again on 2026-12-17** against this copy of the handoff, which adds the account in the title bar, Add server at the rail's foot and `2f`. Everything up to `2e` was already built in #663 and its Mac-review follow-ups (notes below), so those boxes are ticked from the code: this checkout has no browser to run the app. Since then the rebrand renamed the theme group to "Gromi" (Burrow, Midnight, Violet, Forest, Meadow) and set on-accent per theme (Gromi handoff, 4.1 and 4.3), which replaces README's `#121110`/`#2A2320` ink.

> **Notes (0):** `support.js` was not in the handoff, so the screens were read from the HTML source, not rendered. `--on-accent` is in every theme and replaces `#1a1206` everywhere but the checkbox tick, an SVG data URL that cannot read a variable (its ink matches the dark themes' `--on-accent`). A `--window` role is added beside it for the darker ground behind the panels (2a); it goes transparent under a pattern or picture, like `--bg`.

## 1. First run and adding a server
- [x] **1a, route after identity.** In `app.rs`, after `IdentitySetupView` completes, open the workspace shell directly instead of the connect screen. Keep the saved-session auto-reconnect: if there's a last session, reconnect as today.
- [x] **1a, Find a server page.** When no server is saved, the workspace shows only the rail and one main panel with:
  - the title "Find a server" and the intro text
  - a code field, focused on arrival
  - cards for Browse public servers and Host your own
  - the Messages note
  - a one-time hint beside the Add server tile, which never shows again once dismissed or used

  The code field uses the same submit logic as `ConnectForm` (`join_by`, `by_code`), so a code, a server name and a quic:// address all work.
- [x] **1b, Add a server dialog.** Rebuild `AddServerDialog`:
  - title, subtitle and close button
  - the code field with the arrow submit button inside it
  - a live lookup while typing (debounced), showing "Found on N of M rendezvous servers" and the match as a selectable row
  - several matches for a name are listed, and the arrow keys move between them; Enter adds and connects
  - an "or" divider, then the Browse public servers and Host your own rows
  - no Advanced footer
  - states: looking up, no match (with a link to Browse › Rendezvous servers), rendezvous unreachable
- [x] **1c, Browse public servers.** A view of the same dialog:
  - **Header:** back, title, the count of listed servers, a filter field, refresh and close.
  - **Left:** the server list.
    - Each row shows the name, description, Direct/Relayed, online count and coordinates.
    - Servers already saved are marked "added" and open directly.
  - **Right:** the existing `Globe`. Selecting a row lights its pin, and clicking a pin selects its row.
  - **Under the list:** a folding "Rendezvous servers · N/M reachable" section, folded by default. It holds the current `RendezvousList` behaviour: status per host, remove, and add by host or quic://.
  - **Footer:** the selected server's name, Cancel, and "Add & connect".
- [x] **1d, Host your own.** A view of the same dialog:
  - two radio cards: "On this computer", which maps to the existing Create mode (`SessionMode::SelfHost`), and "On an always-on machine" (README open question 3)
  - the server name, using the existing name validation
  - Who can find it: "Code only" (default) or "Public list & globe"
  - a preview of the code with Copy
  - a folding "Publishing" section with the rendezvous servers to publish on (checkboxes), the address people reach (detected), the port, and the reachability note; `ReservedNames` and the IP checks move in here
  - "Keep it running in the menu bar when I close the window"
  - footer: Cancel and "Start server"
  - hide "On this computer" in builds without the `selfhost` feature

> **Notes (1b–1d):** `features/add_server.rs`, with the lookup's pure parts in `server_lookup.rs`. Every match row and a typed address keep an "Add only" button, the old dialog's add-without-connecting. A listing carries no online count, so rows show freshness ("active now", "quiet 2h") in its place. `SessionMode::SelfHost` publishes on one rendezvous, so Publishing offers radios (one rendezvous, or "Nowhere") instead of checkboxes; the choice is the existing `publish_rendezvous` setting. Closing the window already keeps a host running on macOS (Dock) and Windows (tray) and there is no setting to turn that off, so the "Keep it running" checkbox is a one-line note of what happens instead. A saved server reads "Open" in Browse's footer instead of "Add & connect".

- [x] Remove the old connect screen and the "Join a server" / "Create a server" tabs only after confirming everything on the Section 0 list for `connect.rs` and `home.rs` is reachable from `1a`–`1d`.

> **Notes (1a):** The route was already right: `App` opens `AccountView`, which resumes a saved session or shows Home, so only Home changed. Home is now the shell with no server (`home.rs`, pieces shared with the workspace in `shell.rs`): the title bar, a rail (Messages, one tile per saved server, Add server, your avatar) and Find a server. "Identity ready" shows only while no server is saved. A saved server's tile connects on click and its right-click menu offers Connect and Remove from rail; Home has no reachability check (the workspace rail's probes live in a session), so a server that is down says so on the page after the attempt. The relay chip, Agents and Settings moved into the avatar menu, the account card (rename, sign out, recovery phrase, backups) into that menu on Home only, since the phrase is never shown inside a session (CLAUDE.md trap 23), and Social became the Messages tile. Until 2e, Appearance opens the existing popover.
>
> **Old connect screen:** removed with its tabs, `BrowseTab`, `HostRow` and `RendezvousList`, after checking the Section 0 rows for `connect.rs` and `home.rs`: last session → the Find a server page; the rendezvous list → Browse › Rendezvous servers; Join → the code field; Connect by address → the same field; Create → Host your own (give it a join code → Publishing › "Nowhere"); the error panel → the page; the reserved-name 🔑, "via", freshness and Enter of a listed host → Browse rows. `rail::added_server`, `net::find_code` and `session_effects::find_code_mode` are only the native core's now, so they build only with `ffi`.

## 2. Main window
- [x] **2a, floating panels.** Keep the rail, channels, chat and members as separate rounded cards: 14px radius, 8px gaps, on the darker window background. They stay in the existing `grid-layout` grid.
- [x] **2a, title bar.** Centre: the current guild's name. Right: an **Appearance** icon button, then your avatar, name and status dot, which opens your menu (`2f`). Move the other top-right icons:
  - layout and theme → the Appearance panel (`2e`)
  - the servers icon → the Add server tile and the server menu
  - SERVER: DIRECT · IPV4 and DISCONNECT → the server menu (`2b`)
- [x] **2a, rail.** In `features/server_rail.rs`, `features/guilds.rs` and `rail.rs`, build the rail from top to bottom:
  - **Messages tile:** labelled, with an unread badge. It replaces the DM button (`DmHomeButton`).
  - **The connected server:** a capsule with the server chip (status dot, short name, ⌄), then its guilds (keep drag-to-reorder from `guilds.rs`), then a labelled "New guild" tile.
  - **Other saved servers:** one tile each, with a grey dot when not connected. A click switches servers (`SwitchHost`).
  - **At the foot:** a labelled "Add server" tile that opens `1b`. Your avatar is no longer in the rail; it's in the title bar.
  - **Gear badges:** removed from the guild tiles. Guild settings are reached from the guild menu or by right-clicking a guild tile.
- [x] **2a, channels panel.** Clicking the guild name opens the guild menu, so the invite icon and the dashed + beside the name go. Section headings are left-aligned. Your card puts the avatar, name and npub beside icon buttons for mute and deafen, each with an `aria-label`.
- [x] **2a, chat header.** Keep the channel name and topic, Events with its count, and Search as a field. Pins, Saved and the dice move into a ⋮ menu. A members toggle sits at the far right.
- [x] **2b, server menu.** Opened from the server chip. It shows:
  - the server's name
  - the connection status (Connected · Direct · IPv4 · latency) and which rendezvous server it came through
  - the invite code with Copy
  - Server settings, Your connection, New guild
  - Remove from rail
  - Disconnect, in the danger colour
- [x] **2c, guild menu.** Rebuild the menu in `features/guilds.rs`, in groups:
  - Invite people (accent colour) and Create channel
  - Guild settings, Roles, Integrations, and Guild accent as swatches plus a custom colour (reuse `accent_palette.rs`)
  - Mute guild
  - Transfer ownership on its own, marked Owner

  Items the user has no permission for stay hidden, as today.
- [x] **2f, your menu.** Opened from your avatar and name in the title bar. It shows your avatar, name, npub with Copy, and a status picker (Online, Away, Do not disturb, Invisible, or whatever statuses the app has). Then Edit profile, Settings, Agents, Keys & backup (recovery phrase, Drive backup, identity file). Sign out comes last, in the danger colour, and asks to confirm.

> **Notes (2f):** The account menu already had the avatar, name, short npub, the relays, Agents, Settings and Sign out. It now adds Copy beside the npub, a status picker in a session (the app has Online, Away and Do not disturb; there is no Invisible), and Edit profile, which opens the same editor as your card. Sign out asks first, in the menu, with the existing "the key stays on this machine" line. Keys & backup (recovery phrase, Drive backup, identity file) stays in the Home account menu only, because the phrase is never shown inside a session (CLAUDE.md trap 23). On Home there is no status picker or Edit profile: both save through a server session.

- [x] **2d, rearranging.** While "Rearrange by hand" is on, the panel being dragged lifts (shadow plus an accent outline), drop zones show a dashed accent outline, and Esc cancels the drag. Reuse `grid-layout` drag. This task is visual only.

> **Notes (2a–2d):** Menus share one frame (`shell::Menu`): focus moves in, Tab and the arrows stay inside, Escape or a click outside closes, and focus returns to the opener. The server and guild menus mount at the workspace root (`workspace_menus.rs`, CLAUDE.md trap 22).
> - **Rail.** Another saved server is one tile; the guilds it showed before open from that tile's right-click menu ("Open …"), beside Check whether it is up and Remove from rail, which the old strip above them held. Its dot is grey, red when the last check failed; the tooltip says the rest.
> - **Channels panel.** Dividers already draw their name on the left unless a guild picked "—— Line ——" for one; that per-divider choice stays. Camera, share and the soundboard keep their row while in a call; mute and deafen moved onto your card.
> - **Chat header.** The search field opens the filter panel as it is focused and searches on Enter. The members toggle sets a saved `hide_members_panel`; the chat takes the hidden panel's room when they share an edge (`workspace_layout::absorb`), and every panel shows again while rearranging.
> - **2b.** Nothing measures the gateway's latency, so the status line reads "Connected · route" (the voice ping stays in the voice banner). The host strip (`HostBanner`, stacked), the transport and voice-route badges and the debug encryption badge sit in the menu as they were. Remove from rail also disconnects, since the server in use cannot leave the rail while it is open. The phone keeps its old header.
> - **2c.** Delete guild and Leave guild keep their own group under Transfer ownership; Make server default (operator) sits with Mute. The swatches are each theme's accent; the pipette opens the existing palette dialog.
> - **2d.** Escape puts back every panel as the drag found it.

- [x] **2e, Appearance panel.** Replace the `AppearancePanel` popover with a panel that docks where Members was, so the chat stays visible and changes preview live. It has no Done button; × closes it. Sections, in order:
  - **Theme:** two groups, "Discordia" (Ember, Midnight, Violet, Forest, Day) and "Editor classics" (GitHub Dark, One Dark Pro, Dracula, Ayu Mirage, Monokai Pro). Each tile is a small picture of the app in that theme, drawn from its real colours in `themes.rs`.
  - **Accent:** Theme default, swatches and a custom colour. Then "Use my accent in every guild" (the existing "Keep my accent everywhere" setting) with its one-line note.
  - **Background:** Grid, Dots, Aurora, Mesh, Sunset and None, plus "Your image" as one more tile (the existing custom image flow).
  - **Layout:** the existing `LAYOUT_TEMPLATES`, show/hide for the Channels and Members panels and the guild banner, the "Rearrange by hand…" toggle, and Reset.
  - **Text & emoji size:** folded by default, showing the three current values. It opens to the three existing sliders and Reset sizes.

> **Notes (2e):** It opens as a centred dialog in a server and on Home, over a clear backdrop so the window behind still previews each change; docked in the Members slot it replaced Members, or the profile in DMs (changed 2026-12-15). Home has no panels, so no Layout section; Rearrange by hand… closes the dialog, which would cover the panels being dragged. The title bar's layout button is gone: its templates, Rearrange by hand… and the drag hint are in the Layout section. Reset applies Default and shows Channels, Members and the banner again. The guild banner toggle is the new `hide_guild_banner`. Escape also closes the panel; focus moves into it on open and back to the Appearance toggle on close. The phone keeps the popover.

## 3. Finish
- [x] Go through the Section 0 list and confirm every control is reachable. Note where each one went.
- [x] Check every new string has ES, PT, ZH and JA entries in `client/locales/messages.json`.
- [ ] Check every screen in Ember, Day and one editor theme. Check every screen at the smallest window size, and with text size at its maximum.
- [x] Run the client's tests and fix anything that broke.

> **Notes (3):** Not done here: this checkout has no browser and none is installed to look at the app, so the theme, 1024×600 and largest-text pass is left for a run on the Mac. Every new colour is a role and every font size scales with `--ui-scale`, which is what the pass would catch. The strings were checked by `scripts/test-translations.mjs` and a scan of every `i18n::text` call for keys missing from the catalogue. The client's 1362 tests and the grid widget's pass, and clippy passes with `-D warnings` on the default, `--no-default-features` and `--features ffi` builds. `docs/MAP.md` was re-read against the move: the first-screen, rendezvous, layout, invite, accent, activity and form-navigation rows now name the new files, and new rows cover adding a server and menus.
> **After the first look on the Mac:** the member list's crown and screen badges had vanished because the new dialog's text badges reused the class `dxf-badge`; those are `dxf-tag` now, and the new folds are `dxf-disclose`, since an older `dxf-fold` added a second arrow. Menus measured themselves mid-animation, drawn 8% small, so they hung past the window's bottom; they now place by their untransformed size, again whenever they or the window change size, and scroll past the window's height. The New guild tile shows only its +, with "New guild" as its tooltip and "Add a guild on this server" as its name; Add server is the stacked-server icon the Android rail uses, with no text either: "Add a server" is its tooltip and its name.

> **Your account moved to the title bar** (after the Mac review): in a server the rail's avatar repeated your card in the channels panel, so the account is a button beside Appearance — avatar, name and the relays' dot — whose menu is unchanged, on Home and in a server alike. Add server sits at the rail's foot in its place.

> **Sign out from the account menu** (after the Mac review): the menu ends with Sign out. On Home it signs out at once; in a server it marks `SignOutAfterLeave` and leaves the way Disconnect does (trap 17), so the session's end signs out instead of showing Home. A host is asked as for Disconnect, and Keep hosting keeps you signed in. The identity card's own sign out stays.

> **Steady dialogs** (after the Mac review): opening a fold made dialogs jump in height. `steady-height.js` slides a marked dialog to its content's height: taller at once, shorter a moment after content goes (going back a screen, closing a fold). The Host view's "On this computer" form now shares the one scrolling body (its state is `HostForm`, held by `HostView`), so it no longer shows a second scrollbar.

## Section 0 list

Every control in the files Section 0 names, plus the ones the later tasks move
(`guilds.rs` rail and menu, the channels header and your card, the chat header,
`appearance.rs`). Section 3 says where each one went.

| File · component | Controls |
|---|---|
| `home.rs` · `HomeView` | `ConnectForm` mount; version label; Bookmarks, image viewer, DM call panel, error toast, Settings, Agents and profile card dialogs |
| `home.rs` · `TopBar` | relay chip (count, per-relay tooltip); Agents; Social (unread count, opens the Social window); account button → `IdentityCard`; Settings; window drag |
| `connect.rs` · `IdentityCard` | rename (edit, Enter/Esc, save); sign out; colour signature; recovery phrase (Reveal, Cancel, Show the phrase, Hide); Google backup; emoji-in-DMs server (select, Remove, + Add, Save); DM file server; identity file location |
| `connect.rs` · `ConnectForm` | Last session · Reconnect; rendezvous list; Join / Create tabs; code field; Connect by address (server address field); Browse; Create: give it a join code, accept direct connections (+ help), I already forwarded the ports (public IPv4, validation, port note), Publish on (rendezvous select), server name (code preview, validation), `ReservedNames`, description, list publicly, globe location (pick, Remove); submit (Connect / Looking up / Launch); error panel (copy diagnostics); disabled hint |
| `connect.rs` · `RendezvousList` | rows; forget (✕, only when more than one); + Add / Cancel; address (a pasted URL fills the rest); port; secure (wss://); Add; preview line |
| `connect.rs` · `BrowseTab` | ↻ Refresh; loading / empty / unreachable states; host rows; unreachable rendezvous lines; globe (click a pin selects the row and scrolls to it) |
| `connect.rs` · `HostRow` | pick (fills the code); Enter (connects); reserved-name 🔑; freshness · direct/relayed · place · via; description |
| `connect.rs` · `ReservedNames` | names with status; pick (launch under it again); Release |
| `server_rail.rs` · `AddServerDialog` | code / name / quic:// field; Enter; Esc; Cancel; Add; error note |
| `server_rail.rs` · `ServerHeader` | status dot and label; tooltip (name · status · route); ↻ check (other servers); ✕ remove (other servers) |
| `server_rail.rs` · `OtherServer` | a tile per last-seen guild, or one tile; click switches (to that guild); pending pulse; tooltip |
| `server_rail.rs` · `AddServerButton` | "+ server" opens `AddServerDialog` |
| `server_rail.rs` · `SwitchHost` | confirm switch: Stay / Switch, with what would be lost |
| `workspace.rs` · title bar | logo; window drag; `HostBanner` (self-hosted → where your data goes, invite code + copy, copy quic:// address, not published / unlisted, reachability, voice status); `TransportBadge` → topology; `VoiceRouteBadge` (connection routes popover, Close); Reconnecting…; `EncryptionBadge` (debug builds) → topology; Disconnect (→ `StopHostingDialog`: Keep hosting / Stop the server) |
| `workspace.rs` · `LayoutButton` | four `LAYOUT_TEMPLATES`; Rearrange by hand… / Stop rearranging; hint |
| `workspace.rs` · right of the title bar | `AppearanceButton`; Agents; `ServerSettingsButton` (operator); Settings |
| `workspace.rs` · while rearranging | Done rearranging; `RailDock` (dock left, right, top, bottom) |
| `guilds.rs` · rail | DM button (unread badge); guild tiles (select, drag to reorder, right-click menu, unread dot, mention badge); gear badge on owned guilds; + add a guild |
| `guilds.rs` · guild menu | Invite people; Guild accent (→ palette dialog); Guild settings; Integrations; Mute / Unmute server; Make / Unset server default (operator); Roles; Transfer ownership (member picker, Transfer to…, Cancel); Delete guild (confirm, Cancel); Leave guild (confirm, Cancel) |
| `channels.rs` · header | guild name; live event badge; Invite people icon; dashed + (Create a channel form) |
| `channels.rs` · `UserPanel` | voice banner (status, ping, Leave); mute; deafen; camera; share screen; soundboard (click, right-click for volume); voice error; your card → profile editor (name, level, npub, XP bar) |
| `chat.rs` · header | DM call button; private badge; topic; agent notice; open activities; Start an activity (dice); Events; `ChatTools` (Search messages, Pinned messages); Saved messages |
| `appearance.rs` · `AppearancePanel` | text, chat emoji and reaction emoji sliders; Reset sizes; theme tiles; background tiles; accent colour, Reset; Keep my accent everywhere; custom image (Choose image, Remove, Dim slider); Done |

## Where each control went (Section 3)

| Was | Now |
|---|---|
| `HomeView`: `ConnectForm` | Find a server (1a): Reconnect, the error panel, the code field (also takes an address or `quic://`), Browse and Host cards; the Add a server dialog (1b–1d) holds the rest |
| `HomeView`: version label, dialogs | unchanged, in the new Home |
| `TopBar`: relay chip | account menu's relay line (count; which relays answer is its tooltip), and a dot on the account button |
| `TopBar`: Agents, Settings, account → `IdentityCard` | account button in the title bar, beside Appearance; on Home its menu holds `IdentityCard` whole |
| `TopBar`: Social | Messages tile at the top of the rail, with the unread count |
| `TopBar`: window drag | the new title bar |
| `IdentityCard` | unchanged, in the Home account menu (recovery phrase stays out of sessions, trap 23) |
| `ConnectForm`: Join / Create, Browse | Add a server dialog: code view, Browse view, Host view |
| `ConnectForm`: create options (join code, direct connections, forwarded ports and IPv4, Publish on, name and code preview, `ReservedNames`, description, list publicly, globe) | Host → On this computer: name, description, Who can find it (Code only / Public, globe), code preview, Publishing fold, reserved names, connections fold |
| `ConnectForm`: submit, disabled hint | Start server; Add & connect / Open; Connect beside a match |
| `RendezvousList` | Browse → Rendezvous servers fold: rows with reachability, remove (more than one), add (address, port, secure; a pasted URL fills the rest) |
| `BrowseTab`, `HostRow` | Browse view: filter, ↻, states, rows (pick, Enter / double-click connects, 🔑, meta line, description), globe pins |
| `AddServerDialog` (rail) | Add a server dialog's code view; Add only beside a match |
| `ServerHeader` | server chip's status dot; other servers' tile dot and tooltip; ↻ is "Check whether it is up", ✕ is "Remove from rail" in that tile's menu |
| `OtherServer` | one tile per server; its last-seen guilds are "Open …" in its menu |
| `AddServerButton` | Add server tile |
| `SwitchHost` | unchanged |
| Title bar: `HostBanner`, transport, voice route, Reconnecting…, encryption | server menu (2b); the phone keeps its header |
| Title bar: Disconnect (→ `StopHostingDialog`) | server menu → Disconnect, same path |
| `LayoutButton` | Appearance → Layout |
| `AppearanceButton` | Appearance in the title bar (the phone keeps the old button) |
| Agents, Settings (workspace) | account menu in the title bar |
| `ServerSettingsButton` | server menu → Server settings |
| While rearranging: Done rearranging, `RailDock` | unchanged; also Appearance → Stop rearranging |
| Rail: DM button | Messages tile |
| Rail: guild tiles | in the server's capsule: select, drag, right-click → guild menu, unread dot, mention badge |
| Rail: gear on owned guilds | dropped as a badge; owner-only items carry an Owner badge in the guild menu |
| Rail: + add a guild | New guild tile in the capsule; also server menu → New guild |
| Guild menu | 2c menu, every item kept; Mute server is Mute guild |
| Channels header: guild name, live event badge | unchanged; the name opens the guild menu |
| Channels header: invite icon, dashed + | guild menu → Invite people, Create channel |
| `UserPanel`: voice banner, voice error | unchanged |
| `UserPanel`: mute, deafen | your card |
| `UserPanel`: camera, share, soundboard | the call row, while in a call |
| `UserPanel`: your card → profile editor | unchanged |
| Chat header: call button, private badge, topic, agent notice, open activities, Events | unchanged |
| Chat header: Search messages | search field |
| Chat header: Pinned, Saved, Start an activity | ⋮ menu |
| `AppearancePanel` | Appearance panel (2e); Done is ×; Choose image is the Your image tile; Remove and Dim sit under the tiles |
