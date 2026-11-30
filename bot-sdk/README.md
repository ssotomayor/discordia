# discordia-bot

Write a Discordia bot or app in Rust. A bot is a Nostr key that connects to a
server like any member; an app adds a signed manifest, buttons and an activity.

| You want | Use |
|---|---|
| One server you were given an address for | `Bot::connect(url, &identity, name)` — `quic://key@addrs`, or `ws://` on loopback, `wss://` behind TLS |
| Every server whose admin installs your key | `hosted::Hosted::start(identity, manifest, config)` |

## One server

```rust
let id = BotIdentity::from_base58_secret(&std::fs::read_to_string("bot.key")?)?;
let mut bot = Bot::connect("quic://…", &id, "Ping").await?;
bot.register_manifest(&id, &manifest).await?;
while let Some(event) = bot.next_event().await { /* … */ }
```

## Any server (hosted)

```rust
let mut config = hosted::Config::new("Duel", "duel-servers.json");
config.bundle = Some(std::fs::read("index.html")?);
let mut app = hosted::Hosted::start(id, manifest, config).await?;
let link = app.link();
while let Some(event) = app.next().await {
    if let hosted::Event::Message { server, message } = event {
        // reply on the host it came from: link.activity_send(&server, …)
    }
}
```

1. At start the manifest is published to `config.relays`, signed with a `relay`
   tag per relay, and every server in the state file is redialed.
2. An admin pastes the key in Integrations, finds the manifest on relays and
   installs it. Once the server confirms, their client gift-wraps
   `{server, guild_id}` to the key.
3. The app opens it, checks the address, dials, and stays only if the
   server's Ready lists an install. It registers the manifest and answers
   `BundleWanted` with `config.bundle`.
4. When the last guild there uninstalls it (`AppUninstalled` with nothing
   `remaining`) it leaves and forgets the server.

Anyone can send that notice, so the runner dials only `quic://` share strings
with a key and `wss://` host names that resolve to public addresses, caps what
one sender, pending dials and the total may add, and remembers a server that
showed no install. Every field, its default and what a relay learns:
`docs/OPS.md`, "Hosted apps".

Example: `cargo run -p discordia-bot --example wizards -- --hosted`.
