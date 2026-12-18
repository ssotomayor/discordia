# Ops

## Three ways to run it, same binary

| Rung | For | How |
|---|---|---|
| One click | friend groups | "Host my own" in the client — runs the gateway in-process and launches a bundled SFU child; the rendezvous's SFU is used only when friends cannot reach this machine's media ports |
| One box | communities | `curl -fsSL https://usegromi.xyz/install.sh \| sh` on a Linux VPS — [Setting up a box](#setting-up-a-box); `cargo run -p gromi-server` to develop |
| Cluster | giants | not built (entry: demand-gated) |

## Environment

On Windows, `Gromi.exe` includes the app icon and product/version metadata
even in plain Cargo builds. `build.rs` embeds those resources for Cargo;
`dx` owns them when `DX_RUSTC` is set, using `client/Dioxus.toml`.
Its taskbar identity is `com.gromi.app`;
the bundled SFU appears as `Gromi-RTC.exe`, with its version kept in an
internal `rtc-<digest>` directory. WebView2 remains a
Microsoft runtime with separate processes; Task Manager grouping varies by
Windows/runtime version. The installer leaves one top-level Start Menu icon and
no separate uninstall shortcut, so Uninstall lives on that icon's context menu.
Cargo is a development launcher, not a shipped service.

Every server, rendezvous and push relay variable below is also a `--flag` and a key in a
TOML file's `[server]`, `[rendezvous]` or `[push_relay]` table: drop `GROMI_` (or
`GROMI_RENDEZVOUS_`, `GROMI_PUSH_`) and lowercase (`GROMI_QUIC_PORT` → `quic_port`,
`LIVEKIT_URL` → `livekit_url`). A flag beats the variable, which beats the file.
`--config`/`GROMI_CONFIG` names the file, else `/etc/gromi/gromi.toml`
when it exists; a misspelt key or table is refused at start. `LIVEKIT_PORT` is a variable only.

**Server**

| Var | Default | Meaning |
|---|---|---|
| `GROMI_PUBLIC_ADDRESS` | — | IP or DNS name friends reach the box at: first in the share string, and what the bundled SFU advertises and hands callers. Without it, a box behind 1:1 NAT (most clouds) hands callers a private address |
| `GROMI_ADDR` | `0.0.0.0:9000` | plaintext gateway bind — for loopback and a TLS proxy; clients refuse `ws://` to anything else |
| `GROMI_QUIC_PORT` | `9001` | UDP port the QUIC endpoint binds — the one to publish and open; `0` takes a random free one |
| `GROMI_RELAY_URL` | — | an iroh relay (a rendezvous's `/config` names one) that introduces friends behind NAT and carries ciphertext when a punch fails |
| `GROMI_DATA_DIR` | `./gromi-data` | SQLite, media blobs, `livekit-keys`, `quic-secret` (the key in the share string; back it up or friends re-add you) |
| `GROMI_MEDIA_MAX_BYTES` | `2 GiB` | cap on `<data dir>/media`; uploads are refused past it. ⚙ |
| `GROMI_OPERATORS` | — | comma-separated hex pubkeys who own the system guilds, the seeded Lobby among them: every owner right but transfer and leave, and delete only while another guild is the server default. `setup` requires one for a server |
| `GROMI_PUBLIC_HOSTS` | — | comma-separated `host`, `host:port` or URLs clients dial (a DNS name, a reverse proxy). Loopback and every interface IP are always accepted; a login signed for any other address is refused |
| `GROMI_TRUSTED_PROXIES` | — (trust nobody) | comma-separated IPs whose `X-Forwarded-For` names the client — the TLS proxy's address as the gateway sees it, usually `127.0.0.1`. Without it every proxied client shares the proxy's per-address socket share (32), so one client can lock out the rest; a header from any other peer is ignored. The proxy must set it: `proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;`. Under Docker the proxy arrives from the bridge's gateway (the `peer_ip` in the gateway's "upgrade requested" log), and trusting it is safe only when 9000 is published on `127.0.0.1` alone, or anyone reaching 9000 directly could name any client |
| `LIVEKIT_URL` | derived per-connection | SFU URL handed to clients |
| `LIVEKIT_API_KEY` / `_SECRET` | generated into `<data dir>/livekit-keys` on first run | set only for an external SFU (`LIVEKIT_URL`); must match it |
| `LIVEKIT_PORT` | `7880` | port used when deriving the URL (the bundled SFU always binds 7880) |
| `GROMI_LIVEKIT_AUTOSPAWN` | `1` | `0` when LiveKit runs separately |
| `GROMI_ICE_SERVERS` | — | JSON list of `{urls, username, credential}` handed to every voice client; for a box behind NAT with its own TURN |
| `GROMI_PUBLISH_TO` | — | comma-separated `ws://`/`wss://` rendezvous to register on, so friends join by name or code; unset publishes nowhere. Retried with backoff while one is down |
| `GROMI_PUBLISH_NAME` | random code | the name friends type, and every member's server-list label; held by a key derived from `quic-secret`, so a restored backup keeps it. ⚙ |
| `GROMI_PUBLISH_DESCRIPTION` | — | one line beside the name. ⚙ |
| `GROMI_PUBLISH_PUBLIC` | `false` | also list it in each rendezvous's `/discover`; otherwise only the name or code finds it. ⚙ |
| `GROMI_PUBLISH_LOCATION` | — | `lat,lon` for the globe; self-declared, rounded to a tenth of a degree. ⚙ |
| `GROMI_PUSH_RELAY` | `https://push.usegromi.xyz` | the relay that wakes a member's phone when a guild message mentions them and none of their clients is being looked at. Only NIP-44 ciphertext under that phone's own key leaves, to the handle it registered; the relay sees this server's address, the time and the size. `off` sends nothing and refuses registrations (an empty variable counts as unset; an empty flag or file key is off). `https://`, or `http://` on loopback only. Registrations (≤ 4 a key, gone 30 days after the last refresh) are never in a guild export |

⚙ An operator can also set it in the app's **Server Settings** (the server icon beside Agents), which applies at once — a renamed server re-registers on its rendezvous. Set by a flag, variable or the config file, it wins: the dialog shows it read-only and keeps its own value for when the setting is removed. Server Settings also holds what has no variable: the ceilings on every guild's upload sizes, file expiry and message history, who may create guilds, how many each person may own and how many the server holds in all, the guild newcomers land in, and the apps policy.

**Rendezvous**

| Var | Default | Meaning |
|---|---|---|
| `GROMI_RENDEZVOUS_ADDR` | `0.0.0.0:7700` | HTTP bind: `/control`, `/discover`, `/resolve`, `/config`, `/voice-token`, `/voice-evict` |
| `GROMI_RENDEZVOUS_DATA_DIR` | `./rendezvous-data` | name reservations, `reservations.db` (SQLite) |
| `GROMI_RENDEZVOUS_PUBLIC_HOSTS` | — | comma-separated host names (or URLs) hosts dial this rendezvous by; loopback and interface addresses always count. A host's ownership signature names the host it dialled, and one naming anything else is refused, so a rendezvous reached by DNS name refuses every named host until this lists it. Compose fills it from `PUBLIC_HOST` |
| `GROMI_RENDEZVOUS_RELAY_ADDR` | `0.0.0.0:7701` | iroh relay bind, the one that carries ciphertext for hosts behind NAT |
| `GROMI_RENDEZVOUS_RELAY_URL` | — | how clients reach that relay; handed out in `/config` and every entry |
| `GROMI_RENDEZVOUS_TURN_URL` | — | enables the TURN relay: what clients dial, e.g. `turn:rendezvous.example:7702`. Hosts behind NAT keep their calls on their own SFU; friends who cannot reach it are relayed here, ciphertext only |
| `GROMI_RENDEZVOUS_TURN_ADDR` | `0.0.0.0:7702` | UDP bind for the relay's control socket |
| `GROMI_RENDEZVOUS_TURN_PORTS` | `7710-7809` | UDP range relayed media is allocated from; open it with the bind. Roughly eight ports per relayed friend, so the default seats a dozen |
| `GROMI_RENDEZVOUS_TURN_RELAY_IP` | resolved from the URL | the public IPv4 handed out in allocations; set it when the URL's name does not resolve to this machine |
| `GROMI_RENDEZVOUS_TURN_SECRET` | random per start | HMAC secret behind the time-limited credentials; hosts renew theirs over the control stream, so a restart costs nothing |
| `LIVEKIT_URL` / `LIVEKIT_API_KEY` / `LIVEKIT_API_SECRET` | — | a shared SFU for hosts whose media ports nobody outside can reach *and* that have no relay; the rendezvous mints their tokens so no host holds the secret. A host that maps its ports, or has a relay, carries its own calls and ignores this |

**Push relay** (`gromi-push-relay`; `ping <pubkey>` sends a test push to that key's devices through the same database)

| Var | Default | Meaning |
|---|---|---|
| `GROMI_PUSH_ADDR` | `127.0.0.1:7720` | HTTP bind, behind a TLS proxy: `PUT`/`DELETE /v1/devices`, `POST /v1/handles`, `DELETE /v1/handles/{handle}`, `POST /v1/push/{handle}`, `GET /` |
| `GROMI_PUSH_DATA_DIR` | `./push-relay-data` | devices and handles, `push.db` (SQLite) |
| `GROMI_PUSH_PUBLIC_HOSTS` | — | comma-separated host names (or URLs) phones dial the relay by; loopback always counts. A signed request names one, and any other is refused |
| `GROMI_PUSH_TRUSTED_PROXIES` | — (trust nobody) | as the gateway's `GROMI_TRUSTED_PROXIES`: without it every caller is the proxy to the per-address limits. Under compose, the bridge's gateway |
| `GROMI_PUSH_FCM_CREDENTIALS` | — | path to the Firebase service-account JSON (compose: the host path, mounted read-only). Unset: registrations are accepted unchecked and sends are logged, not made |
| `GROMI_PUSH_DM_RELAYS` | `relay::DEFAULT_RELAYS` | comma-separated `wss://` relays the DM watcher may dial, and only while a key is watched there. A device's `relays` narrows this list, never widens it; a device naming none takes all of it |

| Limit | Value |
|---|---|
| Devices per key / handles per device / devices in all | 4, oldest evicted / 64 / 100 000, new ones refused |
| Device expiry | 30 days after its last `PUT`; swept hourly |
| Per address | 60/min on signed routes, 1200/min on `/v1/push`, 32 new devices a day |
| Per handle / per key (DMs) | 20/min and 300/day / 30/min |
| DM watcher | 100 keys per filter, ≤ 8 subscriptions per relay, resubscribed 3 s after a registry change and every 6 h; 100 000 wrap ids remembered. A restart pushes nothing that arrived while it was down |

Deploy the coordinator with `/voice-evict` alongside these clients. A host's
registration grant permits removing seats only from its own room namespace;
an older coordinator cannot enforce shared-SFU kicks.

Serve it on the address it binds, not behind a reverse proxy: the per-address
limits and the check that a host's advertised address is its own both read the
peer's IP, and a proxy makes every host the same peer.

**Client**

| Var | Default | Meaning |
|---|---|---|
| `GROMI_CONFIG_DIR` | OS config dir | identity, settings, release log; a pre-rename `dioxusfun` folder is moved here once |
| `GROMI_WEBVIEW_DEBUG_PORT` | off | Windows Debug only: opt-in loopback WebView diagnostics on a nonzero TCP port; release builds ignore it |
| `GROMI_VAULT` | chosen on first run | `keychain` or `file`: where the passphrase that locks key files lives; a value that disagrees with `vault.backend` is refused |
| `GROMI_RENDEZVOUS_URL` | `ws://rendezvous.usegromi.xyz:7700` | presets the rendezvous; plain `ws://` because the rendezvous is never behind TLS |
| `GROMI_DM_ICE_SERVERS` | `[{"urls":["stun:stun.cloudflare.com:3478"]}]` | JSON list of STUN/TURN servers for private DM calls; each entry accepts `urls`, `username`, `password`. Credentials stay local and are never sent through Nostr |
| `GROMI_DM_RELAY_ONLY` | off | `1` requires a configured TURN server and excludes direct media connections |
| `GIPHY_API_KEY` | the build's | GIF picker key. Read at compile time (CI secret `GIPHY_API_KEY`) and overridden at run time; unset in both hides the GIF button. A job reads secrets when it starts, so a run already going when the secret is set ships without it; CI has no manual trigger, the next push to master builds it in. Searches go from the client to GIPHY; readers fetch the GIF from GIPHY too |
| `GOOGLE_OAUTH_CLIENT_ID`, `GOOGLE_OAUTH_CLIENT_SECRET` | the build's | Google Drive backup and "Sign in with Google" on desktop. Android needs neither: Play services matches the APK to the Cloud project's Android OAuth client by package and signing SHA-1, so a debug APK signed by an unregistered keystore gets a sign-in error. Read at compile time (CI secrets of the same names) and overridden at run time; either unset hides both. The Desktop-app OAuth client of the Google Cloud project, scope `drive.appdata` only. Same rule as `GIPHY_API_KEY`: a run started before the secret existed ships without it |
| `FIREBASE_APP_ID`, `FIREBASE_APP_ID_DEBUG`, `FIREBASE_API_KEY`, `FIREBASE_SENDER_ID`, `FIREBASE_PROJECT_ID` | the build's | Android push. The `android-native` Gradle build reads them from the environment or `-P` properties and writes them as string resources (`resValue`), never into the repo; Firebase reads them when the process starts. Google matches the app by package and app id: `FIREBASE_APP_ID` is `com.gromi.app`'s, `FIREBASE_APP_ID_DEBUG` is `com.gromi.app.debug`'s, and a debug build without its own id has no push rather than borrowing the release one. Client identifiers, not signing material: CI passes the secrets of the same names to PR builds too. Any of the four for a package unset: the APK still builds, Firebase never starts, no device is registered and the setting describes alerts only while the app runs. Not overridable at run time. Same rule as `GIPHY_API_KEY`: a run started before the secret existed ships without it |
| `GROMI_E2EE` | on | `0`/`off` disables media encryption |
| `GROMI_E2EE_KEY` | — | passphrase shared by hand; developer path |
| `GROMI_E2EE_OVERLAP` | off | overlap voice keys across a rekey — **unverified** |
| `GROMI_VOICE_RECORD` | off | a directory: start Diagnostics → *Record calls* at launch, writing there instead of `<config dir>/voice-recordings` |

DM calls wait up to 10 s for ICE gathering before trying the candidates already collected. No candidates produces an explicit connection error; a partial list does not guarantee connectivity through NAT. The default is STUN only: networks requiring a relay still need a configured TURN server.

Guild migration: `cargo run -p gromi-server -- export --guild <uuid> f.json`
then `import f.json` on the target. Fresh ids, pubkeys preserved.

## Community file attachments

| Setting | Default | Where |
|---|---|---|
| File size | 10 MB | Server Settings → Storage and limits (operator only); the same in every guild |
| File lifetime | 7 days | Same place; 1–365 days, applied to new uploads |
| Total media storage | 2 GiB | `GROMI_MEDIA_MAX_BYTES`; shared by files, pictures and sounds |

Expired files cannot be downloaded; the message retains its name and size. The
host checks every minute and removes blobs with no live reference, including
on restart. A live second attachment keeps shared bytes until it expires.
Files remain opaque `.bin` blobs; neither host nor client opens them. After a
successful download the client opens its destination folder, never the file. Windows
marks stored blobs and saved downloads as Internet files. There is no malware
scanner. Expiry cannot remove copies someone already downloaded. Profile and
community artwork, stickers and inline chat pictures follow their existing
reference/retention rules; file expiry applies to **Attach file** uploads.

## DM voice calls

| Property | Behavior |
|---|---|
| Scope | One-to-one voice, both clients open; no guild server or LiveKit room required |
| Signaling | Gromi-specific versioned kind 24133 rumor inside NIP-59 kind 1059; NIP-40 expiration and authenticated 60 s freshness checks; not interoperable with other clients' call drafts |
| Identity | Nostr-authenticated SDP binds the WebRTC DTLS fingerprint to the contact; relays carry encrypted signaling, never audio |
| Media | Native WebRTC, DTLS-SRTP; existing Rust microphone DSP, echo reference and playback mixer |
| Consent | Incoming panel with Accept/Decline; microphone opens only after acceptance |
| Devices | First accepted device receives the offer; other incoming panels are dismissed |
| Connectivity | Default STUN attempts direct media; restrictive NAT/firewalls require TURN. Direct calls expose peer network addresses to the other participant |
| Teardown | End call closes the peer connection, capture, playback and tasks; network interruption gets a 15 s recovery window |

TURN is a separate service (for example self-hosted coturn), not bundled or
automatically deployed. Configure its public address, authentication and media
ports, then supply credentials to both clients. The iroh relay cannot replace it.

PowerShell example, before launching Gromi:

```powershell
$env:GROMI_DM_ICE_SERVERS = '[{"urls":["stun:turn.example.org:3478"]},{"urls":["turn:turn.example.org:3478?transport=udp","turns:turn.example.org:5349?transport=tcp"],"username":"alice","password":"YOUR_TURN_PASSWORD"}]'
$env:GROMI_DM_RELAY_ONLY = '1'
```

Verify two identities on different networks, then repeat with relay-only mode.
Check decline, timeout, hangup, mute/deafen, volume and application exit. Automated
peer tests use synthesized PCM and real Opus decoding without audio hardware.

## Hosted apps

An app run by its developer serves every server that installs its key
(`gromi_bot::hosted`, #557). The admin's client tells it where, over
relays, only after the host confirms the install; the host never dials out
(trap 39). Run the example: `cargo run -p gromi-bot --example wizards -- --hosted`.

What the app's operator sets (`hosted::Config`):

| Field | Default | What it does |
|---|---|---|
| `relays` | `gromi_nostr::relay::DEFAULT_RELAYS` (the client's) | Read install notices and publish the manifest; named as `relay` tags on the manifest so admins send there |
| `state_file` | — (required) | Servers served, recent refusals, notices acted on; redialed at start |
| `caps.per_sender` | 8 | Servers one notice sender may add |
| `caps.pending` | 8 | Notices dialing but unproven, plus deferred ones |
| `caps.servers` | 64 | Servers in all |
| `refusal` | 10 min | A server that showed no install is not dialed again; a notice for it meanwhile is deferred to the end, not dropped |
| `forget_after` | 7 days | A saved server unreachable this long is forgotten |
| `allow_private` | off | Dial private, loopback, link-local addresses and IP literals; `ws://` still loopback only |
| `bundle` | none | Activity bundle offered when a host asks for its hash |

The example reads `WIZARDS_RELAYS` (comma-separated) and `WIZARDS_ALLOW_PRIVATE=1`.

| Party | Learns |
|---|---|
| Relay | A kind 1059 wrap to the app's key: size, NIP-40 expiration (3 days), a timestamp fuzzed up to 2 days back; the admin's IP when publishing, the app's when subscribing. Not the sender, server or guild |
| Relay that also watches a server | Could correlate a wrap reaching app X with X connecting to that server seconds later |
| App | The admin's key, the server address and the guild id |
| Server | That the app connected, like any member |

## Published names

| Situation | Rendezvous behavior |
|---|---|
| Host quits or is killed | Socket closes; live listing and its voice grant go at once |
| Host loses its link or sleeps | Dropped after 60 s without a pong (pinged every 20 s) |
| Name not live for 1 day | Reservation expires (`ReservationCaps::ttl_secs`); checked on every claim and by the hourly `sweep`, which also refreshes live names so a restart cannot expire them |
| Coordinator restarts | Reloads reservations from disk; hosts register again |
| Same identity registers a name it holds | Accepted, even while an earlier session lingers: that one gets `Superseded` and its client stops re-registering. Hexadecimal key casing is ignored |
| Another identity requests a reserved name | `already taken — reserved by a different identity` |
| One address claims many names or hosts | Past 16 new names, or 16 live hosts, from one address (an IPv6 /64) it is refused: keys are free, addresses are not. A name the key already holds is kept regardless. 10,000 names and 10,000 live hosts in all (`ReservationCaps`) |
| `/discover` | The first 500 public hosts by name; each entry at most 16 transport addresses |
| Owner sends signed `ListNames` | Its names, live or with seconds until expiry — the Create tab's "Your names here" |
| Owner sends signed `ReleaseName` | Removes the reservation only after the live session has ended |
| Operator frees a name | `sqlite3 reservations.db "DELETE FROM reservations WHERE slug = '<code>'"` while it runs; the table is the only copy, read on every claim |

Name-handling fixes require updating the rendezvous service; updating only the
desktop client does not change the remote registry.

## Reachability

Every connection that leaves the machine is QUIC, authenticated by the key in
the `quic://key@addrs` share string the host banner copies, or in the
rendezvous entry. The plaintext gateway binds loopback only.

| Setup | You | LAN friend | Friend over the internet |
|---|---|---|---|
| Self-host, nothing else | loopback | share string with the LAN address ("Accept direct connections" starts enabled for new hosts) | direct with global IPv6 and an open firewall; otherwise unreachable |
| + rendezvous | loopback | punched, or carried by the relay | gateway introduced or relayed; voice tries usable local routes before the shared SFU |
| + port mapping (UPnP/NAT-PMP/PCP or manual) | loopback | direct | direct on the forwarded QUIC UDP port; voice on this machine's SFU when media ports are usable |
| Community server | loopback or `wss://` proxy | QUIC by share string | QUIC by share string or by the name it publishes (`GROMI_PUBLISH_TO`), or `wss://` through a TLS proxy (`GROMI_PUBLIC_HOSTS`) |

Port mapping failure is the normal case and never stops hosting. It also
measures hairpin NAT for diagnostics. LiveKit keeps LAN candidates alongside the
advertised public address, so hairpin is not required. The check uses a temporary
challenge responder on the mapped media TCP port before LiveKit starts; a
successful probe releases that port before starting the bundled SFU.
The bundle pins LiveKit 1.13.9; overriding `LIVEKIT_BUNDLE_VERSION` with a version
before 1.13.6 loses internal candidates with an explicit public `node_ip`.
SFU readiness requires an authenticated room-list request and a live child,
not just an open TCP port. Startup failures, including occupied media ports,
use the existing rendezvous SFU fallback when available.

Automatic mapping asks UPnP-IGD, NAT-PMP and PCP for a router at once, while
the QUIC endpoint binds, then maps through each router that answered in that
order, continuing after one refuses or renumbers media ports. Only methods
whose router answered get a second round. UDP and ICE/TCP grants are
kept independently; grants on the same public IP combine across methods.
Signaling can use the gateway if its public port is unavailable. PCP retains its mapping
nonce and renews against the granted lifetime. The first successful QUIC
address and granted port survive selection of a voice mapping from another
method, even when their public IPs differ. An unverified manual address cannot
replace a router-granted QUIC mapping or usable automatic voice mapping.
Under "I already forwarded the ports", a public IPv4
address selects fixed QUIC UDP 9001; the form lists the configured media ports.
Manual IPv4 is offered as unverified; callers verify media connectivity. Global IPv6 is tried without
port mapping, but requires the host firewall and the caller's IPv6 connectivity.

Voice tokens offer interleaved IPv4/IPv6 addresses of the same local SFU.
For literal IP endpoints without an HTTP(S) proxy, the client races up to two
unauthenticated TCP probes, staggered by 250 ms, within a 1.5 s total budget.
It prefers the first reachable endpoint but keeps every alternative: TCP
reachability does not prove media connectivity. Authenticated LiveKit joins
remain sequential to avoid duplicate-identity eviction. DNS endpoints and
proxy configurations retain the ordinary connection attempts. Before any remote caller
confirms local voice, exhausting those addresses can select the shared SFU
once for the whole host session, reissuing every caller's tokens. Loopback/LAN
reports cannot select it; after remote local success, a later failure cannot
move existing calls. Without a shared offer, local failures remain errors.
The banner tooltip reports the attempted route or fallback reason.
A caller none of those addresses are routable from (IPv4-only, say, against an
IPv6-only host) still reaches the SFU's signaling: the gateway serves it at
`/sfu/*`, the client dials that through a loopback listener riding its gateway
connection (direct QUIC or the relay, ciphertext either way), and tries it last.
Media then goes by ICE, through the rendezvous's TURN when nothing direct works.
Release builds log to `<config dir>/logs/gromi.log` (macOS
`~/Library/Application Support/gromi`, Windows `%APPDATA%\gromi`);
`grep 'voice route:'` there, on the host and on a caller, shows why a call
landed where it did. Credentials never appear in those lines.
Android also writes every line to logcat under the tag `Gromi`, since a
release APK's private storage cannot be read: `adb logcat -s Gromi`, or a
bug report taken from Developer options while the app is frozen.

The workspace shows separate Server and Voice indicators on hosts and guests.
Server follows the selected QUIC path, including relay-to-direct changes.
Voice uses selected WebRTC candidate-pair stats for send/receive, independently
of the signaling URL; missing stats remain unknown. Click Voice for local
endpoints and route reports from current callers, refreshed every five seconds.
Only route labels are shared, only within that channel; reports are client telemetry.

## Moving from Discordia

There is no bridge release: a Discordia client looks for `Discordia-*` assets and never sees a Gromi release. Install Gromi by hand once; after that it updates itself.

| What | Where it goes | How |
|---|---|---|
| Desktop data (`discordia` or `dioxusfun` config folder) | `gromi` | First launch: renamed, or copied, checked, then switched, with `MOVED-TO-GROMI.txt` left in the old folder |
| Vault key (keychain `com.discordia.app`) | `com.gromi.app` | Copied and read back on first launch; the old entry stays |
| `DISCORDIA_*` variables | `GROMI_*` | Read when the `GROMI_*` name is unset or empty, and logged |
| Server config `/etc/discordia/discordia.toml` | `/etc/gromi/gromi.toml` | Copied at start; read in place if the copy fails |
| Default data folder `./discordia-data` | `./gromi-data` | Moved when serving; an explicit `data_dir` stays where it is |
| systemd units, `/var/lib/discordia`, the `discordia` user, `/opt/discordia` compose and volumes | the `gromi` names | `gromi-server setup` finds them and asks; under `--yes` only `--move-discordia` moves them. Old units are disabled, never deleted |
| Docker images | `ghcr.io/<owner>/gromi-{server,rendezvous,push-relay}` | `discordia-*` images get no new tags: repin |
| Android | `com.gromi.app`, a new app | It can't read the old app's data. Restore with the 12 words or the Drive backup ("Coming from Discordia?" on first run). Settings start fresh |
| macOS | bundle `com.gromi.app` | Microphone, camera and screen recording prompt again |

Synced data (Nostr profile, read marks, XP, reactions, call history, backups, links) is written under `gromi` names and read under both. Gromi servers, relays and Signposts accept Discordia logins and signatures. A Gromi client can't log in to a Discordia server, and a device still on Discordia doesn't see what Gromi wrote.

## Setting up a box

On a Linux x86_64 VPS:

```bash
curl -fsSL https://usegromi.xyz/install.sh | sh              # systemd, the default
curl -fsSL https://usegromi.xyz/install.sh | sh -s -- --docker
sudo gromi-server setup --dry-run                             # every file and command, nothing done
```

The installer downloads the latest `gromi-server-linux`, checks it against
`release-signing.pub` with minisign, installs it in `/usr/local/bin` and runs
`setup`. Rerun it to upgrade: with a config present and no arguments it only
replaces the binary and restarts. `setup` asks what runs here (server,
rendezvous or both), the public address (detected: an interface's public IPv4,
else STUN), operator keys (at least one for a server, or nobody owns the Lobby), and whether to run TURN and lend the SFU to other
hosts. A server is asked which rendezvous to publish on (none by default), and
then its name, description and whether to list it publicly. Every question is a
flag, and `--yes` takes the defaults (`setup --help`). A rerun reads the existing
file as its defaults and keeps keys it does not manage; `--publish-to none` stops publishing.

| | systemd (default) | `--docker` |
|---|---|---|
| Config | `/etc/gromi/gromi.toml`, 0640 root:gromi | `/opt/gromi/gromi.toml` (`--dir`), mounted read-only |
| Runs | `gromi-server.service`, `gromi-rendezvous.service`, user `gromi`, hardened, state in `/var/lib/gromi` | published images at `--image-tag`; compose `name: gromi` pins the project |
| SFU | bundled child of the server, advertising the public address on 7880–7882 | `livekit` container, host network, `deploy/livekit.yaml`, keys in `.env` |
| Plaintext gateway | `127.0.0.1:9000` | published on `127.0.0.1:9000` |
| Firewall | `ufw` or `firewalld` when active, else the port list is printed | same |
| Share string | printed at the end; later `sudo gromi-server share` | `docker compose -f … exec gromi gromi-server share` |

Back up `quic-secret` in the server's data directory: it is the key in the
share string, and the published name's owner. TLS is not set up (`wss://` through a proxy, `public_hosts`); QUIC needs none.

A rendezvous lists only addresses matching the IP the registration came from, so
the advert carries `public_address` resolved to an IP. An IPv4 box registering
over IPv6 (a rendezvous with an AAAA record) is listed without a direct address.

## Deploying the test box

CI builds the three images on every push to `master` (`deploy-images` in
`ci.yml`, gated on `test`) and pushes them to
`ghcr.io/<owner>/gromi-{server,rendezvous,push-relay}`, tagged `latest` and the short
sha. **Never build on the deployment box**: the server crate needs more RAM than
a small VPS has, and the OOM killer picks among the containers already running.
The `buildcache` tag beside them is BuildKit's layer cache, not an image; the
dependencies are a `cargo-chef` layer, rebuilt only when a manifest changes.

Updating is then a pull, from a directory holding only `docker-compose.yml`,
`deploy/livekit.yaml` and `.env`:

```bash
cd /opt/gromi
docker compose pull && docker compose -p gromi up -d
```

`deploy/update-rendezvous.sh` does the rendezvous half from any machine with
SSH to the box: it writes a `docker-compose.override.yml` that pins the image
and turns on the TURN relay, opens the UDP ports in ufw, restarts the one
service and probes the relay from outside. `IMAGE_TAG=<short sha>` pins,
`DRY_RUN=1` prints the remote steps.

Rolling back is the same command against an older sha in the image tag. Keep
the deploy directory off any checkout an agent or a timer writes to — a compose
file read out of a working tree is whatever revision that tree last held.

| Trap | Why |
|---|---|
| `-p gromi` | volumes are project-scoped; a different project name orphans `gromi_*` and the box comes up empty |
| `.env` is required | compose uses `${LIVEKIT_API_KEY:?}`, so a missing key fails at start rather than falling back to LiveKit's public `devkey` |
| All three restart together | the gateway, the rendezvous and the SFU must agree on the LiveKit pair |
| `deploy/livekit.yaml` carries no `keys:` | `LIVEKIT_KEYS` supplies them, so a copied file never carries a secret |
| Off loopback the gateway needs QUIC reachable | `9001/udp` published and open (`GROMI_QUIC_PORT`); `GROMI_RELAY_URL` so a blocked UDP port still connects |

## The website

`usegromi.xyz` is a Next.js static export in `site/`, served by the VPS's
nginx from `/var/www/discordia.world`. The VPS never runs Node: it has no
toolchain and cannot build, so `out/` is produced elsewhere and synced in.

| Name | Serves | How |
|---|---|---|
| `usegromi.xyz`, `www` | the site, HTTPS | nginx vhost `usegromi.xyz`, root `/var/www/discordia.world`, certbot cert `usegromi.xyz`, `error_page 404 /404.html`, `/_next/static/` immutable for a year |
| `app.usegromi.xyz` | `wss://` gateway proxy to 127.0.0.1:9000 | nginx vhost `app.usegromi.xyz`, WebSocket upgrade, 1 h timeouts, `X-Forwarded-For` set; the gateway runs with `GROMI_TRUSTED_PROXIES=127.0.0.1` |
| `rendezvous.usegromi.xyz` | plain `ws://…:7700`, no proxy, no TLS | bare A record; the rendezvous must see real peer addresses |
| `push.usegromi.xyz` | the push relay, HTTPS | nginx vhost to 127.0.0.1:7720, `X-Forwarded-For` set; the relay trusts the bridge gateway it arrives from |
| `*.discordia.world` | the same four, for Discordia clients and self-hosts | every name above under the old domain, in each `*_PUBLIC_HOSTS` beside the new one; `same_relay` counts both push names as one relay |

DNS is Cloudflare, every record **DNS only**: a proxied record breaks the rendezvous, QUIC and the `wss://` login.

| Path | What happens |
|---|---|
| Push to `master` touching `site/**` | `site.yml` builds; if the `SITE_DEPLOY_KEY` secret is set it rsyncs `out/` to `SITE_HOST:SITE_ROOT` (repo variables, default `root@151.243.137.35:/var/www/discordia.world`) |
| Pull request touching `site/**` | `site.yml` builds only |
| By hand | `site/deploy.sh` from a machine holding the VPS key; same rsync |

The deploy key is an ed25519 keypair made for this: the private half in the
secret, the public half in `authorized_keys` on the VPS. Every DNS record stays
unproxied in Cloudflare; a proxied record broke the rendezvous, QUIC and the
`wss://` login at once. `Downloads.tsx` asks the GitHub releases API at page
load, so a new release needs no site deploy; the site has no analytics.

## Devcontainer

A Linux box holding nothing but this repo, for agent sessions run with
`--dangerously-skip-permissions`. `.devcontainer/`, one comment per decision.

```bash
devcontainer up --workspace-folder .
devcontainer exec --workspace-folder . bash     # then: claude --dangerously-skip-permissions
devcontainer up --workspace-folder . --remove-existing-container   # after editing .devcontainer/
```

| Thing | How | Note |
|---|---|---|
| Egress | `init-firewall.sh`, re-applied every start | default deny; a new upstream host needs a line **and an image rebuild** |
| Commit + push | the host's SSH agent forwarded to `/ssh-agent` | no key crosses; commits are SSH-signed, not OpenPGP |
| `.git/config`, `.git/hooks`, `.cargo` | read-only binds | so a hostile `build.rs` cannot make *host* git run code. Costs `git push -u` — push with `git push origin HEAD` |
| Claude skills, hooks, memory, transcripts | bound from `~/.claude` | credentials are **not** — `claude /login` in the container |
| `/effort` | fails with `EBUSY` | `~/.claude/settings.json` is a read-only *single-file* bind. `rename()` over a mountpoint is EBUSY whatever the mode, so `:rw` would not help — the `:ro` is what stops the agent disarming its own deny list and guard hook. Use `claude --effort <level>`, or `effortLevel` in `.claude/settings.local.json` |
| `target/` | named volume | the host's is 50GB of Mach-O |
| `dx` | pinned to `DIOXUS_CLI_VERSION` in `ci.yml` | bump both, plus the literal in `windows-release.yml` |
| Client | compiles, never runs | no display for wry, no audio device, screen capture is Windows/macOS-only |
| SFU | `LIVEKIT_BUNDLE_SKIP=1`, autospawn off | unset to build a server that embeds one |
| Site | `cd site && npm run dev` on 3100, `npm run build && npm run preview` on 8787 | the only ports compose publishes to the host, loopback only; recreate the container after editing `.devcontainer/` |

## Release platforms

| Platform | Published assets |
|---|---|
| Linux x86_64 | Server only; AppImage releases paused. Client compilation/tests continue in CI. |
| Windows | Server, client installer and portable ZIP |
| macOS ARM64 | Server and client DMG |
| Android ARM64 | Client APK |

Each asset keeps its minisign signature. Existing Linux installations remain usable; the server keeps receiving releases.

`prepare-prerelease` reserves the run's tag at its exact commit before compilation. A queued run already superseded by another push skips publication; reruns reuse a matching tag. The publisher verifies the tag again after signing and rejects missing or changed tags. This avoids requesting extra workflow-write permissions when master advances during a build; failed builds can leave a tag without a release.

## Android release APK

`ci.yml`'s `android-native` job builds the ARM64 APK on PRs (unsigned artifact) and on a manual pre-release run that includes Android (signed release asset). `publish-prerelease` waits for Android and publishes seven binaries plus their seven minisign signatures. The Android certificate is separate from minisign; its public SHA-256 is `android-native/release-signing.sha256`.

| Repository secret | Value |
|---|---|
| `ANDROID_KEYSTORE_BASE64` | Base64 of the release JKS; alias `gromi` |
| `ANDROID_KEYSTORE_PASSWORD` | JKS password |
| `ANDROID_KEY_PASSWORD` | Private-key password |

The build step also reads the five `FIREBASE_*` secrets (Client variables above); a fork without them builds without push.

Keep the JKS and passwords backed up **outside the repository**; no private key belongs in an artifact, cache or release. Reuse that key for every update. The published APK is the native app (`android-native/`); `android-native/tools/sign_release.py` aligns before signing and verifies the APK and committed certificate before publishing the output. `android-native/tools/verify_release.py` checks the package, the debuggable flag, the version and the core library; versionCode follows the CI run number. `android-native/tools/webrtc_jar.py --apk` requires WebRTC's class definitions in the DEX.

```sh
ANDROID_NDK_HOME=… android-native/tools/build-core.sh --release
gradle -p android-native :app:assembleRelease -PversionCode=862 -PversionName=v0.1.0-pre.862
python android-native/tools/sign_release.py --input android-native/app/build/outputs/apk/release/app-release-unsigned.apk --output target/android-release/Gromi-android-arm64.apk --keystore /private/release.jks --build-tools "$ANDROID_HOME/build-tools/34.0.0"
```

Signing reads passwords from the two environment variables named above. Platform 35, build-tools 34.0.0, NDK 27.2.12479018, Java 21 and Rust target `aarch64-linux-android` are required; `GROMI_VERSION` must be set for the core build, or the app calls itself a local build and never updates.

| Variant | Launcher name | Application ID |
|---|---|---|
| Release | Gromi | `com.gromi.app` |
| Debug | Debug Gromi | `com.gromi.app.debug` |

Android release builds check GitHub using the installed versionCode. Settings → Updates downloads the ARM64 APK to private storage with streaming minisign verification (256 MiB limit). Install update waits for calls to finish and ordered session teardown, then Android asks for source permission and installation confirmation. Cancelling preserves the verified download for retry. The installer rejects a different package, certificate, or unexpected/non-newer version. Install the first updater-capable APK manually; future releases can use this flow. Physical permission/cancel/install testing is pending.

Debug and release coexist with independent data; debug never offers release installation. Older debug builds used the release application ID and cannot be updated with the release key; export the recovery phrase before replacing one. The new debug package does not migrate those older installs. Never uninstall as part of CI or packaging.

## Who can read what

| Party | Control | Voice / video |
|---|---|---|
| Network path | encrypted (QUIC, keyed to the host) | encrypted (DTLS-SRTP) |
| Rendezvous relay, when used | ciphertext only — it sees the two keys and the timing | **readable** by its SFU, unless E2EE is on |
| TLS proxy in front of a community server | **readable** by the proxy's operator | encrypted |
| Host | readable | readable |
| LAN friend | encrypted | encrypted |
| Bots | as a client: QUIC by share string, or `ws://` on loopback and `wss://` through the TLS proxy; a hosted app is told the address over relays (Hosted apps) | — |

DMs are in none of these rows: they are Nostr gift wraps on relays, and a relay
learns only that somebody messaged you.

| Push | Sees |
|---|---|
| Push relay | a device's FCM token and the key that registered it, which handles it holds, and per push a time and a size. Mention bodies are NIP-44 to the handle's key; a DM push carries the gift wrap relays already publish |
| Google (FCM) | the same, plus the recipient's key and an inline DM's gift wrap: ciphertext whose sender only the phone can open |

## Release profile comparison

| Command | Scope |
|---|---|
| `cargo test -p gromi-protocol --release` | Existing release baseline |
| `cargo test -p gromi-protocol --profile release-lto` | Optional thin-LTO candidate; same optimization level and panic behavior |
| `cargo build -p gromi --profile release-lto` | Full-client candidate build |

The protocol test executable on Windows was 2,562,048 bytes with release and 2,538,496 with release-lto. Both ran all 59 tests successfully. This does not establish a client-wide speed or size improvement; release automation continues using its existing profile. [Cargo profile settings](https://doc.rust-lang.org/cargo/reference/profiles.html).

`node scripts/measure-thinlto.cjs` measures five launches per profile after
both binaries have been built; output is under `target/thinlto-stage4/`.
