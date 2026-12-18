// Everything the app replica shows. All of it is made up; only FACTS comes from the code.
import type { SpriteName } from "./sprites";

/** Checked against the code before shipping; the code wins when they differ. */
export const FACTS = {
  // protocol/src/lib.rs
  emojiPerGuild: 100, // MAX_EMOJIS_PER_GUILD
  soundsPerGuild: 48, // MAX_SOUNDS_PER_GUILD
  soundSeconds: 5.5, // MAX_SOUND_SECS
  stickerSide: 160, // MAX_STICKER_SIDE
  uploadMb: 10, // MAX_GUILD_UPLOAD_BYTES
  minFileDays: 1,
  maxFileDays: 365, // MAX_FILE_RETENTION_DAYS
  defaultFileDays: 7, // DEFAULT_FILE_RETENTION_DAYS
  storageGb: 2, // DEFAULT_MEDIA_MAX_BYTES
  // agent/src/config.rs, Limits::default
  asksPerMemberPerHour: 20,
  dailyTokens: "200k",
};

export const LANGUAGES = [
  { lang: "en", name: "English", english: "English", hello: "Hi!", sprite: "waver" },
  { lang: "es", name: "Español", english: "Spanish", hello: "¡Hola!", sprite: "talker" },
  { lang: "pt-BR", name: "Português (Brasil)", english: "Brazilian Portuguese", hello: "Olá!", sprite: "keeper" },
  { lang: "zh-Hans", name: "简体中文", english: "Simplified Chinese", hello: "你好", sprite: "smith" },
  { lang: "ja", name: "日本語", english: "Japanese", hello: "こんにちは", sprite: "lantern" },
] as const satisfies readonly { lang: string; name: string; english: string; hello: string; sprite: SpriteName }[];

export const LANGUAGE_LIST = (() => {
  const names = LANGUAGES.map((l) => l.english);
  return `${names.slice(0, -1).join(", ")} and ${names[names.length - 1]}`;
})();

export type PersonId = "bramble" | "juniper" | "fennel" | "thistle" | "gus" | "mossbot" | "pip";

export type Person = {
  name: string;
  sprite: SpriteName;
  color: string;
  tile: string;
  kind?: "bot" | "agent";
};

export const PEOPLE: Record<PersonId, Person> = {
  bramble: { name: "Bramble", sprite: "keeper", color: "#F2C14E", tile: "#3A2A40" },
  juniper: { name: "Juniper", sprite: "waver", color: "#6FAE5E", tile: "#2F3A2A" },
  fennel: { name: "Fennel", sprite: "courier", color: "#6FAE5E", tile: "#2A2F45" },
  thistle: { name: "Thistle", sprite: "smith", color: "#6FAE5E", tile: "#3A2733" },
  gus: { name: "Old Gus", sprite: "lantern", color: "#8FB8E8", tile: "#3A3322" },
  mossbot: { name: "Mossbot", sprite: "botto", color: "#E3D3C6", tile: "#2A3036", kind: "bot" },
  pip: { name: "Pip", sprite: "talker", color: "#C9A8F2", tile: "#33263F", kind: "agent" },
};

export const ME: PersonId = "bramble";
export const SERVER = { name: "Mossy Hollow", host: "Bramble's laptop", online: 7 };
export const ME_CARD = { role: "Elder", npubShort: "npub1gn0m…7f2c", npubLong: "npub1gn0m3qy3m8kx…v7f2c", tag: "#7f2c" };

export type Guild = { name: string; emoji: string; tile: string; round: boolean; pill?: "active" | "unread" };

export const RAIL = {
  unreadDms: 3,
  online: 6,
  guilds: [
    { name: "Toadstool Tavern", emoji: "🍄", tile: "#3a1626", round: false, pill: "active" },
    { name: "Acorn Exchange", emoji: "🌰", tile: "#C98F2A", round: true, pill: "unread" },
    { name: "Lantern Club", emoji: "🏮", tile: "#2a2440", round: true },
    { name: "Garden Raiders", emoji: "🛡️", tile: "#24343a", round: true },
    { name: "Pebble Pals", emoji: "🪨", tile: "#33302a", round: true },
    { name: "Moonlit Choir", emoji: "🌙", tile: "#1f2244", round: true, pill: "unread" },
  ] satisfies Guild[],
  saved: [
    { name: "Fernwood", label: "🌲", tile: "#22331f", glyph: false },
    { name: "Burrow 42", label: "B42", tile: "#2e2236", glyph: true },
  ],
};

export const GUILD = { name: "Toadstool Tavern", emoji: "🍄" };

export type Channel = {
  name: string;
  kind: "text" | "voice";
  locked?: boolean;
  active?: boolean;
  unread?: boolean;
  inside?: PersonId[];
};

export const CHANNELS: { category: string; channels: Channel[] }[] = [
  { category: "Noticeboard", channels: [{ name: "rules", kind: "text", locked: true }] },
  {
    category: "Hearth",
    channels: [
      { name: "general", kind: "text", active: true },
      { name: "harvest-log", kind: "text", unread: true },
      { name: "Fireside", kind: "voice", inside: ["juniper", "fennel"] },
      { name: "Snoring Corner", kind: "voice", locked: true },
    ],
  },
  {
    category: "Quest party",
    channels: [
      { name: "Raid Night", kind: "voice" },
      { name: "Duos", kind: "voice" },
      { name: "Trios", kind: "voice" },
      { name: "Moonlit Room", kind: "voice", locked: true },
    ],
  },
];

export const TOPIC = { channel: "general", topic: "Where the tavern gathers", events: 4 };

/** A run of message text: plain, a mention, or bold. "\n" in plain text breaks the line. */
export type Part = string | { mention: string } | { bold: string };

export type RaidRow = { who: PersonId; score: string; trolls: number; naps: number };

export type Message = {
  who: PersonId;
  at: string;
  body: Part[];
  report?: { title: string; status: string; rows: RaidRow[]; file: string };
  reactions?: { emoji: string; count: number; mine?: boolean }[];
};

export const DIVIDER = "Tonight";

export const HERO_MESSAGES: Message[] = [
  {
    who: "mossbot",
    at: "21:02",
    body: [
      "🍄 Harvest tallied: ",
      { bold: "18 mushrooms" },
      ", 3 foragers.\n🏆 ",
      { mention: "Juniper" },
      " +6 · season total 41\n🏆 ",
      { mention: "Fennel" },
      " +6 · season total 33\n🏆 ",
      { mention: "Bramble" },
      " +6 · season total 29",
    ],
  },
  { who: "juniper", at: "21:05", body: ["who's up for raid night? full moon, and the cave trolls are restless 🌕"] },
  {
    who: "fennel",
    at: "21:08",
    body: ["carried. again. 😌"],
    report: {
      title: "RAID REPORT · Cavern of Echoes",
      status: "VICTORY",
      rows: [
        { who: "fennel", score: "2,840", trolls: 14, naps: 3 },
        { who: "juniper", score: "2,410", trolls: 11, naps: 5 },
        { who: "bramble", score: "1,975", trolls: 9, naps: 7 },
        { who: "thistle", score: "1,120", trolls: 4, naps: 9 },
      ],
      file: "raid-report-2026-12-17.png",
    },
    reactions: [
      { emoji: "🍄", count: 3, mine: true },
      { emoji: "🌰", count: 2 },
      { emoji: "🫖", count: 1 },
    ],
  },
  { who: "bramble", at: "21:12", body: [{ mention: "Pip" }, " what did I miss while I was in the Snoring Corner?"] },
  {
    who: "pip",
    at: "21:12",
    body: [
      "Juniper is planning raid night for the full moon, Fennel topped the Cavern of Echoes report with 2,840, and Mossbot paid out the harvest: you're at 29 🍄. Thistle put the kettle on.",
    ],
  },
];

export const HERO_TYPING: { who: PersonId; text: string } = { who: "thistle", text: "Thistle is typing…" };

export const MEMBER_GROUPS: { role: string; members: { who: PersonId; crown?: boolean }[] }[] = [
  { role: "Elder", members: [{ who: "bramble", crown: true }] },
  { role: "Foragers", members: [{ who: "juniper" }, { who: "fennel" }, { who: "thistle" }] },
  { role: "Lantern Keeper", members: [{ who: "gus" }] },
  { role: "Apps", members: [{ who: "mossbot" }, { who: "pip" }] },
];
export const OFFLINE = 12;

export const HERO_LABEL =
  "The Gromi desktop app: the Toadstool Tavern guild open on #general, with gnome friends chatting, a bot and an AI agent";
export const HERO_CAPTION =
  "Toadstool Tavern on a server called Mossy Hollow, running on Bramble's laptop. Mossbot is a bot, Pip is an AI agent.";

export const KEY_CARD = {
  signature: ["#7B83E8", "#6FAE5E", "#D9D35A", "#E8933A", "#6FAE5E", "#E86A9A", "#5B8CFF", "#6FAE5E", "#5AC3D9", "#E86A9A", "#7B83E8", "#F2C14E"],
  phrase: ["acorn", "lantern", "moss", "pebble", "fern", "kettle", "moon", "thistle", "burrow", "spoon", "willow", "ember"],
  shown: 3,
  sameKey: [
    { icon: "🍄", name: "Toadstool Tavern", where: "Gromi · Mossy Hollow" },
    { icon: "🌲", name: "Fernwood", where: "Gromi · a friend's server" },
    { icon: "🟣", name: "Any Nostr app", where: "Damus, Amethyst, Primal…" },
  ],
};

export const AGENT = {
  name: "Pip",
  blurb: "Answers when someone @mentions it",
  providers: ["Anthropic", "OpenAI-compatible", "Ollama", "Coding agent"],
  chosen: "Ollama",
  endpoint: "localhost:11434",
  model: "llama3.1:8b",
  budget: [
    { label: "Asks per member, per hour", value: String(FACTS.asksPerMemberPerHour), fill: 34 },
    { label: "Tokens per day", value: FACTS.dailyTokens, fill: 55 },
    { label: "Most one guild may use per day", value: "50k", fill: 25 },
  ],
};

export const AGENT_CHAT: Message[] = [
  { who: "juniper", at: "21:20", body: [{ mention: "Pip" }, " riddle for raid night? something about trolls"] },
  {
    who: "pip",
    at: "21:20",
    body: ["What has roots nobody sees, is taller than trees, up, up it goes, and yet never grows? 🏔️"],
  },
  { who: "fennel", at: "21:21", body: ["a mountain. a troll mountain"] },
];
export const AGENT_THINKING = "Pip is thinking…";

export const BOT = {
  name: "Mossbot",
  tag: "#9fa8",
  channel: "#general",
  bio: "Counts every mushroom. Trusts no squirrel.",
  npub: "npub1m0ssb0t7…q4n75qrw",
  signature: ["#6FAE5E", "#5AC3D9", "#E8933A", "#7B83E8", "#D9D35A", "#E86A9A", "#6FAE5E", "#A57BE8", "#5AC3D9", "#F2C14E", "#7B83E8", "#E86A9A"],
  /** `options` above zero opens them in the card; none runs at once. */
  commands: [
    { name: "Forage", about: "Go foraging and earn mushrooms", options: 6 },
    { name: "Plant", about: "Plant an acorn for a friend", options: 1 },
    { name: "Trade", about: "Swap 2 🍄 for 1 🌰", options: 1 },
    { name: "Scores", about: "This week's harvest table", options: 0 },
    { name: "Riddle", about: "One from the old oak", options: 0 },
  ],
  chips: ["/forage", "/plant @Juniper", "/trade 2🍄", "/scores", "/riddle"],
};

export type PickerItem = string | { sprite: SpriteName };

export const PICKER = {
  categories: ["🕘", "🍄", "😀", "👋", "🐻", "🍔", "⚽", "💡"],
  recent: ["🍄", "🌰", "🫖", "🌕", "🐸", "🪵", "🍂", "🕯️"],
  guild: [
    { sprite: "waver" },
    { sprite: "talker" },
    { sprite: "keeper" },
    { sprite: "courier" },
    { sprite: "smith" },
    { sprite: "lantern" },
    { sprite: "botto" },
    { sprite: "flame" },
    "🧀",
    "🪺",
    "🍓",
    "🦔",
    "🐌",
    "🌻",
    "🪴",
    "🔮",
  ] satisfies PickerItem[],
  stickers: ["waver", "courier", "smith"] satisfies SpriteName[],
};

/** Sample settings on Mossy Hollow; each is under its ceiling in FACTS. */
export const LIMITS = [
  { label: "Largest upload", hint: "Images, clips and files in chat", value: "8 MB", fill: 78 },
  { label: "Largest sticker", hint: `Shown up to ${FACTS.stickerSide} px`, value: "512 KB", fill: 22 },
  { label: "Largest avatar or banner", hint: "For every member", value: "2 MB", fill: 30 },
  { label: "Keep files for", hint: "Then they're cleaned up", value: "30 days", fill: 18 },
  { label: "Storage for everything", hint: "Across every guild here", value: `${FACTS.storageGb} GB`, fill: 40 },
];

export const SHARE = {
  code: "mossy-hollow-42",
  scheme: "quic://",
  address: "c0ffee…9a2b@203.0.113.7:9001,192.168.1.20:9001",
};
