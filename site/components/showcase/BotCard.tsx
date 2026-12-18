import { CaretRight, Play } from "@phosphor-icons/react/ssr";
import Sprite from "@/components/Sprite";
import { BOT } from "@/lib/showcase";
import Badge from "./Badge";
import Banner from "./Banner";
import Signature from "./Signature";

export default function BotCard() {
  return (
    <div
      className="card-float bot-card"
      role="img"
      aria-label={`${BOT.name}'s profile card: a verified bot with ${BOT.commands.length} commands, ${BOT.commands.map((c) => c.name).join(", ")}, that run in ${BOT.channel}.`}
    >
      <Banner height={84} />
      <div className="bot-card-body">
        <span className="bot-card-avatar">
          <Sprite name="botto" px={3.5} />
        </span>
        <div className="bot-card-name">
          <span className="dot-up" />
          <strong>{BOT.name}</strong>
          <span className="bot-card-tag">{BOT.tag}</span>
          <Badge kind="bot" />
          <span className="verified">✓ Key verified</span>
        </div>
        <div className="bot-card-runs">
          <span className="label-mono">COMMANDS · {BOT.commands.length}</span>
          <span>
            Runs in{" "}
            <code>
              <i>●</i> {BOT.channel}
            </code>
          </span>
        </div>
        <div className="commands">
          {BOT.commands.map((c) => (
            <div key={c.name} className="command">
              <div>
                <strong>{c.name}</strong>
                <small>{c.about}</small>
              </div>
              {c.options ? (
                <span className="command-opts">
                  {c.options}
                  <CaretRight size={16} />
                </span>
              ) : (
                <span className="command-run">
                  <Play size={14} weight="fill" />
                </span>
              )}
            </div>
          ))}
        </div>
        <div className="bot-key">
          <div className="bot-key-head label-mono">
            <span>NOSTR PUBLIC KEY</span>
            <span>COPY</span>
          </div>
          <code>{BOT.npub}</code>
          <Signature colors={BOT.signature} thin />
        </div>
        <span className="bot-card-bio">{BOT.bio}</span>
        <div className="bot-card-actions">
          <span>+ Add contact</span>
          <span>Message</span>
        </div>
      </div>
    </div>
  );
}
