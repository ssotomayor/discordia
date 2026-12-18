import { MagnifyingGlass } from "@phosphor-icons/react/ssr";
import Sprite from "@/components/Sprite";
import { FACTS, GUILD, PICKER } from "@/lib/showcase";

export default function EmojiPicker() {
  return (
    <div
      className="card-float picker"
      role="img"
      aria-label={`The emoji picker: recently used emoji, ${PICKER.guild.length} of ${GUILD.name}'s ${FACTS.emojiPerGuild} custom emoji, and its stickers.`}
    >
      <div className="picker-search">
        <MagnifyingGlass size={16} />
        Search emoji…
      </div>
      <div className="picker-body">
        <div className="picker-cats">
          {PICKER.categories.map((c) => (
            <span key={c}>{c}</span>
          ))}
        </div>
        <div className="picker-main">
          <span className="label-mono">RECENTLY USED</span>
          <div className="picker-grid">
            {PICKER.recent.map((e) => (
              <span key={e}>{e}</span>
            ))}
          </div>
          <span className="picker-head label-mono">
            <span>{GUILD.name.toUpperCase()}</span>
            <span>
              {PICKER.guild.length} / {FACTS.emojiPerGuild}
            </span>
          </span>
          <div className="picker-grid">
            {PICKER.guild.map((e, i) => (
              <span key={i}>{typeof e === "string" ? e : <Sprite name={e.sprite} px={e.sprite === "flame" ? 3 : 1.7} />}</span>
            ))}
          </div>
          <span className="picker-head label-mono">STICKERS</span>
          <div className="picker-stickers">
            {PICKER.stickers.map((s) => (
              <span key={s}>
                <Sprite name={s} px={2.6} />
              </span>
            ))}
          </div>
        </div>
      </div>
    </div>
  );
}
