import {
  ArrowRight,
  Check,
  Code,
  DownloadSimple,
  EnvelopeSimple,
  Export,
  Fingerprint,
  Gauge,
  Hash,
  Key,
  LockSimple,
  Package,
  Plus,
  Robot,
  Screencast,
  SlidersHorizontal,
  Smiley,
  SquaresFour,
  Sticker,
  Terminal,
  Translate,
  UserSwitch,
  Waveform,
  WifiSlash,
  Eye,
  Cpu,
  Scales,
} from "@phosphor-icons/react/ssr";
import type { Icon } from "@phosphor-icons/react";
import type { ReactNode } from "react";
import Downloads from "@/components/Downloads";
import Fireflies from "@/components/Fireflies";
import Fit from "@/components/Fit";
import GlobeLoader from "@/components/GlobeLoader";
import LatestRelease from "@/components/LatestRelease";
import NightForest from "@/components/NightForest";
import Peekers from "@/components/Peekers";
import Sprite from "@/components/Sprite";
import AgentChat from "@/components/showcase/AgentChat";
import AgentSetupCard from "@/components/showcase/AgentSetupCard";
import AppWindow from "@/components/showcase/AppWindow";
import BotCard from "@/components/showcase/BotCard";
import EmojiPicker from "@/components/showcase/EmojiPicker";
import { KeyCard, SameKey } from "@/components/showcase/KeyCard";
import LimitsPanel from "@/components/showcase/LimitsPanel";
import { BOT, FACTS, HERO_CAPTION, LANGUAGES, LANGUAGE_LIST, SERVER, SHARE } from "@/lib/showcase";
import { GITHUB } from "@/lib/site";

const TRUST = [
  "Free, no account to sign up for",
  `In ${LANGUAGES.length} languages`,
  "No analytics, no telemetry",
  "Signed builds from public CI",
];

const FEATURES: { title: string; body: string; icon: Icon }[] = [
  {
    title: "Text and voice channels",
    body: "Guilds with roles, moderation, custom emoji, a soundboard and levels that each guild defines for itself.",
    icon: Hash,
  },
  {
    title: "DMs no server can read",
    body: "Encrypted Nostr gift wraps (NIP‑17, NIP‑44) carried by relays. They never touch a Gromi server.",
    icon: EnvelopeSimple,
  },
  {
    title: "Screen share with the sound",
    body: "Share a window or the whole screen with its audio, turn on a camera, or pop a stream into its own window.",
    icon: Screencast,
  },
  {
    title: "Encrypted calls",
    body: "Voice and screen share are encrypted end to end. The media relay only ever forwards ciphertext.",
    icon: Waveform,
  },
  {
    title: "Bots and AI agents",
    body: "Bots built with the Rust SDK, and agents that answer with the model you choose. More below.",
    icon: Robot,
  },
  {
    title: "A room you rearrange",
    body: "Panels drag, resize and snap to presets like furniture. Your layout comes back next time.",
    icon: SquaresFour,
  },
  {
    title: "Take your guild with you",
    body: "Export a guild with every member's key intact, and bring it up under another operator.",
    icon: Export,
  },
  {
    title: "Works offline, at home",
    body: "Home and your DMs need no server at all. A guild appears when you connect to one.",
    icon: WifiSlash,
  },
];

const WAYS = [
  { name: "Gromi app", note: "server inside" },
  { name: "gromi-server", note: "one binary" },
  { name: "ghcr.io/…/gromi-server", note: "Docker" },
];

type Point = { title: string; body: ReactNode; icon: Icon };

const NOSTR: Point[] = [
  {
    title: "A keypair, made on your device",
    body: "Your public key (an npub) is how people find you. Your secret key (an nsec) proves it's you, and never leaves your device.",
    icon: Fingerprint,
  },
  {
    title: "Twelve words to get it back",
    body: "Save a recovery phrase when you create it, or back it up to a hidden folder in your Google Drive. Nobody else holds a copy.",
    icon: Key,
  },
  {
    title: "DMs that follow you",
    body: "Direct messages are encrypted for the people in them and travel through Nostr relays, never through a Gromi server. They show up in other Nostr apps too.",
    icon: LockSimple,
  },
  {
    title: "Already on Nostr? Bring your key",
    body: "Import your nsec and the same identity works on every Gromi server, and in Damus, Amethyst or Primal.",
    icon: UserSwitch,
  },
];

const AGENTS: Point[] = [
  {
    title: "Any model, even one on your own machine",
    body: "Use Anthropic, or anything that speaks the OpenAI API: OpenAI, OpenRouter, or Ollama, vLLM and LM Studio running locally, so nothing leaves the house.",
    icon: Cpu,
  },
  {
    title: "Or a coding agent",
    body: "Plug in Claude Code, Codex or Goose over the Agent Client Protocol. Each reply starts fresh in its own empty folder, so one person's request never leaks into another's.",
    icon: Terminal,
  },
  {
    title: "A budget you set",
    body: "Cap asks per member per hour, tokens per day, and how much any one guild may use. When the budget runs out, the agent says so and waits for tomorrow.",
    icon: Gauge,
  },
  {
    title: "Honest about where words go",
    body: "An agent's profile tells members which provider reads what it reads. The server operator decides whether guilds can install apps freely, only approved ones, or none.",
    icon: Eye,
  },
  {
    title: "Bots with real commands",
    body: "The Rust bot SDK speaks the same protocol as the app. Commands show up on the bot's card with descriptions and options, and run in the channel you have open.",
    icon: Code,
  },
];

const TILES = [
  { value: String(FACTS.emojiPerGuild), label: "custom emoji per guild" },
  { value: String(FACTS.soundsPerGuild), label: `sounds on the soundboard, ${FACTS.soundSeconds} s each` },
  { value: `${FACTS.uploadMb} MB`, label: "the most any upload can be" },
  { value: `${FACTS.minFileDays}–${FACTS.maxFileDays}`, label: "days a server keeps files" },
];

const EMOJI: Point[] = [
  {
    title: "Each guild, its own set",
    body: `Up to ${FACTS.emojiPerGuild} custom emoji, plus stickers and a soundboard of up to ${FACTS.soundsPerGuild} short sounds. Members with “Manage emojis & stickers” look after them.`,
    icon: Smiley,
  },
  {
    title: "Take favourites to your DMs",
    body: "Save a guild's emoji to your own set, and use it in direct messages anywhere.",
    icon: Sticker,
  },
];

const LIMIT_POINTS: Point[] = [
  {
    title: "The operator sets the limits",
    body: `Largest upload, sticker and avatar size (up to ${FACTS.uploadMb} MB each), how long files are kept (${FACTS.minFileDays} to ${FACTS.maxFileDays} days, ${FACTS.defaultFileDays} by default), and how much storage the whole server may use.`,
    icon: SlidersHorizontal,
  },
  {
    title: "Guilds can only be stricter",
    body: "A guild may keep its message history for less time than the server allows, never more. Everyone sees the limits of the server they're on.",
    icon: Scales,
  },
];

const STEPS = [
  {
    title: "Create a server",
    body: "Open Gromi, choose Host your own, and give it a name. Put it on the globe, or keep it code-only.",
  },
  {
    title: "Launch",
    body: "The server and voice start inside the app. Your data lives in your own folder, and you're the operator.",
  },
  {
    title: "Share the code",
    body: "Friends type it into their app. The signpost at usegromi.xyz introduces them without showing your address.",
  },
];

const FAQ: { q: string; a: string }[] = [
  {
    q: "What is Nostr, and do I need to know about it?",
    a: "No. It's an open standard for identity and messages. In Gromi it means your account is a key you hold, not a row in someone's database, and your DMs work in other Nostr apps too.",
  },
  {
    q: "Do I need an email or a phone number?",
    a: "No. Your account is a key made on your device. There's no Gromi account to sign up for and nothing to verify.",
  },
  {
    q: "Who can read my messages?",
    a: "Guild channels are stored by whoever runs that server, so its operator can read them. DMs are encrypted for the people in them and travel through Nostr relays. Voice and screen share are encrypted end to end.",
  },
  {
    q: "What if I lose my key?",
    a: "Restore it from the twelve-word recovery phrase, or from the optional backup in a hidden Google Drive folder. Nobody else holds a copy, so nobody else can restore it for you.",
  },
  {
    q: "Can I run an AI agent with my own model?",
    a: "Yes. Point it at Ollama, vLLM or LM Studio on your own machine, or any OpenAI-compatible endpoint, or use Anthropic. You set its budget, and its profile tells members which provider their words go to.",
  },
  {
    q: "Who pays for an agent?",
    a: "Whoever set it up, with their own API key, which is why the hourly cap per member and the daily token cap are on by default. A cap on what any one guild may use is one setting away.",
  },
  {
    q: "Who decides how big uploads can be?",
    a: `The server's operator: largest upload, sticker and avatar (up to ${FACTS.uploadMb} MB), how long files are kept, and total storage. Guilds can choose shorter message history, never longer.`,
  },
  {
    q: "What happens if the server I use shuts down?",
    a: "Your identity and DMs are unaffected, because neither lives on the server. Guilds can be exported with every member's key intact and brought up by someone else.",
  },
  {
    q: "Do I need to open ports to host?",
    a: "No. The signpost at usegromi.xyz introduces friends to your machine without showing your address, connects directly where it can, and relays encrypted traffic where it can't.",
  },
  {
    q: "Which languages does it speak?",
    a: `${LANGUAGE_LIST}. It follows your system language by default. Change it on the first screen, in Appearance, or in Settings › Language.`,
  },
  {
    q: "Which platforms does it run on?",
    a: "The app ships for macOS on Apple silicon, Windows and Android. Linux desktop builds are paused for now. The server runs on Linux, macOS and Windows, and as a Docker image.",
  },
];

const SIGNING_KEY = "RWRC4u05WSE3oLs4o2ZKddADDC0QrOba58PqVBVYxog366q5Hk3wrTdM";

function Eyebrow({ n, children }: { n: number; children: ReactNode }) {
  return (
    <p className="eyebrow caption-3">
      <span aria-hidden="true" />
      {String(n).padStart(2, "0")} / {children}
    </p>
  );
}

function Points({ items, tone }: { items: Point[]; tone?: "amber" }) {
  return (
    <ul className="points">
      {items.map(({ title, body, icon: I }) => (
        <li key={title}>
          <span className={`icon-tile${tone ? ` icon-tile-${tone}` : ""}`}>
            <I size={20} aria-hidden="true" />
          </span>
          <div>
            <h3 className="heading-6">{title}</h3>
            <p>{body}</p>
          </div>
        </li>
      ))}
    </ul>
  );
}

export default function Home() {
  return (
    <main id="main">
      <section id="top" className="hero" data-inview>
        <NightForest />
        <Fireflies count={18} seed={3} />
        <div className="wrap hero-inner">
          <img className="hero-mark" src="/gromi-mark-on-dark.svg" alt="" width={150} height={162} />
          <a className="release-pill" href="#download">
            <span className="live-dot" aria-hidden="true" />
            <LatestRelease />
          </a>
          <h1 className="hero-title">
            Chat you
            <br />
            <span className="accent-text">actually own.</span>
          </h1>
          <p className="hero-lede">
            Gromi is a cozy Discord alternative you host yourself. Text and voice, screen sharing, bots and AI agents, and
            DMs no server can read. Your account is a Nostr key only you hold, and friends join your server with a code.
          </p>
          <div className="hero-actions">
            <a className="btn btn-primary btn-xl button-md" href="#download">
              <DownloadSimple size={20} weight="bold" aria-hidden="true" />
              Download Gromi
            </a>
            <a className="link-arrow button-md" href="#hosting">
              Or host a server for friends
              <ArrowRight size={18} weight="bold" aria-hidden="true" />
            </a>
          </div>
          <ul className="trust caption-2">
            {TRUST.map((t) => (
              <li key={t}>
                <span aria-hidden="true">
                  <Check size={13} weight="bold" />
                </span>
                {t}
              </li>
            ))}
          </ul>

          <Fit className="hero-window">
            <div className="stage">
              <Peekers
                items={[
                  { sprite: "waver", left: "120px" },
                  { sprite: "talker", left: "470px", delay: 0.6 },
                  { sprite: "lantern", right: "300px", delay: 1.1 },
                  { sprite: "botto", right: "120px", delay: 0.3 },
                ]}
              />
              <AppWindow />
              <span className="stage-shroom stage-shroom-left" aria-hidden="true">
                🍄
              </span>
              <span className="stage-shroom stage-shroom-right" aria-hidden="true">
                🍄
              </span>
            </div>
          </Fit>
          <div className="hero-phone">
            <Peekers
              items={[
                { sprite: "waver", left: "18%", peek: true },
                { sprite: "keeper", right: "18%", peek: true, delay: 2.4 },
              ]}
            />
            <AppWindow compact />
          </div>
          <p className="hero-caption caption-2">{HERO_CAPTION}</p>
        </div>
      </section>

      <section id="features" className="section" data-inview>
        <div className="wrap">
          <div className="section-head" data-reveal>
            <Eyebrow n={1}>Features</Eyebrow>
            <h2 className="section-title">Everything a guild needs, in a native app.</h2>
            <p className="section-lede">
              Written in Rust, not a web page in a frame. Voice, video and the mixer run natively, and nothing in it phones
              home.
            </p>
          </div>
          <span className="features-smith bob" aria-hidden="true">
            <Sprite name="smith" px={4} />
          </span>
          <ul className="feature-grid">
            {FEATURES.map(({ title, body, icon: I }) => (
              <li key={title} className="card feature" data-reveal>
                <span className="icon-tile icon-tile-lg">
                  <I size={22} aria-hidden="true" />
                </span>
                <h3 className="heading-6">{title}</h3>
                <p>{body}</p>
              </li>
            ))}
          </ul>
          <div className="wide-card ways" data-reveal>
            <div className="wide-copy">
              <span className="icon-tile icon-tile-lg">
                <Package size={22} aria-hidden="true" />
              </span>
              <h3 className="heading-5">One binary, three ways</h3>
              <p>
                The desktop app has the server built in. The same server ships on its own for a box of your own, and as a
                Docker image.
              </p>
            </div>
            <ul className="ways-list">
              {WAYS.map((w) => (
                <li key={w.name}>
                  <code>{w.name}</code>
                  <span>{w.note}</span>
                </li>
              ))}
            </ul>
          </div>
          <div className="wide-card langs" data-reveal>
            <div className="wide-copy">
              <span className="icon-tile icon-tile-lg">
                <Translate size={22} aria-hidden="true" />
              </span>
              <h3 className="heading-5">Speaks your language</h3>
              <p>
                The whole app comes in {LANGUAGE_LIST}. It follows your system language, and you can switch any time, even
                on the very first screen.
              </p>
              <ul className="lang-chips">
                {LANGUAGES.map((l) => (
                  <li key={l.lang} lang={l.lang}>
                    {l.name}
                  </li>
                ))}
              </ul>
            </div>
            <ul className="hellos" aria-label="Hello in each language">
              {LANGUAGES.map((l, i) => (
                <li key={l.lang}>
                  <span lang={l.lang} className="hello bob" style={{ animationDelay: `${i * 0.4}s` }}>
                    {l.hello}
                  </span>
                  <Sprite name={l.sprite} />
                </li>
              ))}
            </ul>
          </div>
        </div>
      </section>

      <section id="nostr" className="section section-tint" data-inview>
        <div className="wrap split">
          <div className="split-copy">
            <div className="section-head" data-reveal>
              <Eyebrow n={2}>Nostr</Eyebrow>
              <h2 className="section-title">
                Your key is <span className="accent-text">your account.</span>
              </h2>
              <p className="section-lede">
                No email, no phone number, no company in the middle. Gromi accounts are Nostr keys: an open standard that
                many apps already understand.
              </p>
            </div>
            <Points items={NOSTR} />
          </div>
          <div className="split-visual" data-reveal>
            <div className="perch">
              <Peekers items={[{ sprite: "keeper", right: "20px", px: 3.2 }]} />
              <KeyCard />
            </div>
            <SameKey />
          </div>
        </div>
      </section>

      <section id="agents" className="section" data-inview>
        <div className="wrap">
          <div className="section-head section-head-wide" data-reveal>
            <Eyebrow n={3}>Bots &amp; AI agents</Eyebrow>
            <h2 className="section-title">
              Invite a gnome <span className="accent-text">that thinks.</span>
            </h2>
            <p className="section-lede">
              Bots run your commands. Agents answer like a guild member when someone mentions them, with the model you pick,
              on a budget you set.
            </p>
          </div>
          <div className="split split-top agents-split">
            <div className="split-copy">
              <Points items={AGENTS} />
            </div>
            <div className="split-visual" data-reveal>
              <div className="perch">
                <Peekers items={[{ sprite: "talker", left: "-8px", px: 3.2, delay: 0.4 }]} />
                <AgentSetupCard />
              </div>
              <AgentChat />
            </div>
          </div>
          <div className="split split-flip bot-split">
            <div className="split-visual" data-reveal>
              <BotCard />
            </div>
            <div className="split-copy bot-copy" data-reveal>
              <h3 className="heading-4">Every bot shows what it can do.</h3>
              <p className="section-lede">
                Open a bot&apos;s card and its commands are listed with what they do. ▶ runs a command straight away, ›
                opens its options right in the card. Its key is verified like anyone else&apos;s, so you know it&apos;s
                the real {BOT.name}.
              </p>
              <ul className="chips" aria-label={`${BOT.name}'s commands`}>
                {BOT.chips.map((c) => (
                  <li key={c}>
                    <code>{c}</code>
                  </li>
                ))}
              </ul>
            </div>
          </div>
        </div>
      </section>

      <section id="emoji" className="section section-tint" data-inview>
        <div className="wrap">
          <div className="section-head section-head-wide" data-reveal>
            <Eyebrow n={4}>Emoji, stickers &amp; sounds</Eyebrow>
            <h2 className="section-title">
              Your guild’s inside jokes, <span className="accent-text">on your terms.</span>
            </h2>
            <p className="section-lede">
              Every guild brings its own emoji, stickers and soundboard. The person who runs the server decides how big
              files can be and how long they&apos;re kept, because it&apos;s their disk.
            </p>
          </div>
          <ul className="tiles">
            {TILES.map((t) => (
              <li key={t.label} className="tile" data-reveal>
                <strong className="accent-text">{t.value}</strong>
                <span>{t.label}</span>
              </li>
            ))}
          </ul>
          <div className="pair">
            <div className="pair-col" data-reveal>
              <EmojiPicker />
              <Points items={EMOJI} />
            </div>
            <div className="pair-col" data-reveal>
              <div className="perch">
                <Peekers items={[{ sprite: "courier", right: "16px", px: 3.2, delay: 0.9 }]} />
                <LimitsPanel />
              </div>
              <Points items={LIMIT_POINTS} tone="amber" />
            </div>
          </div>
        </div>
      </section>

      <section id="hosting" className="section" data-inview>
        <div className="wrap">
          <div className="split hosting-split">
            <div className="section-head" data-reveal>
              <Eyebrow n={5}>Hosting</Eyebrow>
              <h2 className="section-title">
                A key only you hold.
                <br />
                A server you run.
                <br />
                <span className="accent-text">Friends join with a code.</span>
              </h2>
              <p className="section-lede">
                Hosting is a button, not a weekend. The desktop app runs the server and voice inside itself. No ports to
                open: where a direct connection can&apos;t be made, traffic is relayed, still encrypted.
              </p>
            </div>
            <div className="hosting-globe" data-reveal>
              <GlobeLoader />
              <span className="globe-label caption-2">
                <span className="live-dot" aria-hidden="true" />
                {SERVER.name} · {SERVER.online} online
              </span>
            </div>
          </div>
          <div className="steps-wrap">
            <span className="steps-courier" aria-hidden="true">
              <span className="trot">
                <Sprite name="courier" px={2.6} />
              </span>
            </span>
            <ol className="steps">
            {STEPS.map((s, i) => (
              <li key={s.title} className="step" data-reveal>
                <span className="step-n" aria-hidden="true">
                  {i + 1}
                </span>
                <h3 className="heading-5">{s.title}</h3>
                <p>{s.body}</p>
              </li>
            ))}
            </ol>
          </div>
          <div className="share" data-reveal>
            <p className="caption-2 muted">What a code looks like, and the address it stands for:</p>
            <div className="share-row">
              <code className="share-code">{SHARE.code}</code>
              <code className="share-addr" tabIndex={0} aria-label={`The address: ${SHARE.scheme}${SHARE.address}`}>
                <span>{SHARE.scheme}</span>
                {SHARE.address}
              </code>
            </div>
            <p className="caption-2 dim">
              Prefer a box of your own? The same server ships as a standalone binary and a Docker image. The{" "}
              <a href={`${GITHUB}/blob/master/docs/OPS.md`}>ops guide</a> covers public hosts, reachability and TLS.
            </p>
          </div>
        </div>
      </section>

      <section id="faq" className="section" data-inview>
        <div className="wrap faq">
          <div className="faq-head" data-reveal>
            <Eyebrow n={6}>Questions</Eyebrow>
            <h2 className="section-title">Questions people ask first</h2>
            <span className="faq-lantern bob" aria-hidden="true">
              <Sprite name="lantern" px={4} />
            </span>
          </div>
          <div className="faq-list">
            {FAQ.map((f, i) => (
              <details key={f.q}>
                <summary>
                  <span className="faq-n" aria-hidden="true">
                    {String(i + 1).padStart(2, "0")}
                  </span>
                  <span className="faq-q">{f.q}</span>
                  <Plus className="faq-plus" size={20} aria-hidden="true" />
                </summary>
                <p>{f.a}</p>
              </details>
            ))}
          </div>
        </div>
      </section>

      <section id="download" className="section section-download" data-inview>
        <div className="wrap">
          <div className="dl-panel">
            <Fireflies count={10} seed={11} />
            <Downloads
              intro={
                <>
                  <Eyebrow n={7}>Download</Eyebrow>
                  <h2 className="dl-title">
                    Get Gromi <span className="accent-text">tonight.</span>
                  </h2>
                  <p className="section-lede">
                    Every build comes from a public GitHub Actions run and is signed. Nothing in the app reports back to
                    anyone.
                  </p>
                </>
              }
              lineup={
                <div className="lineup" aria-hidden="true">
                  {(["waver", "talker", "smith", "keeper", "botto"] as const).map((s, i) => (
                    <span key={s} className="bob" style={{ animationDelay: `${i * 0.3}s` }}>
                      <Sprite name={s} px={3.4} />
                    </span>
                  ))}
                </div>
              }
            />
          </div>
          <div className="verify" data-reveal>
            <h3 className="heading-5">Check a download</h3>
            <p className="muted">
              Releases are signed with minisign. The public key is in the repository as <code>release-signing.pub</code>,
              and every file has a <code>.minisig</code> beside it.
            </p>
            <pre className="verify-cmd" tabIndex={0} aria-label="The command that checks a download">
              <code>
                <span>minisign -Vm</span> Gromi-macos-arm64.dmg <span>-P</span> {SIGNING_KEY}
              </code>
            </pre>
          </div>
        </div>
      </section>
    </main>
  );
}
