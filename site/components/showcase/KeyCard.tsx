import { CheckCircle } from "@phosphor-icons/react/ssr";
import { KEY_CARD, ME, ME_CARD, PEOPLE } from "@/lib/showcase";
import Avatar from "./Avatar";
import Signature from "./Signature";

export function KeyCard() {
  return (
    <div
      className="card-float key-card"
      role="img"
      aria-label={`${PEOPLE[ME].name}'s account: a Nostr public key, the colour signature drawn from it, and a twelve word recovery phrase, blurred.`}
    >
      <div className="key-who">
        <Avatar who={ME} size={48} />
        <div>
          <strong>
            {PEOPLE[ME].name} <span>{ME_CARD.tag}</span>
          </strong>
          <code>{ME_CARD.npubLong}</code>
        </div>
      </div>
      <Signature colors={KEY_CARD.signature} />
      <span className="key-note">This colour signature comes from the public key. Nobody else has it.</span>
      <div className="phrase">
        <span className="phrase-head label-mono">
          <span>RECOVERY PHRASE · ONLY ON YOUR DEVICE</span>
          <span>REVEAL</span>
        </span>
        <div className="phrase-words">
          {KEY_CARD.phrase.map((w, i) => (
            <span key={w} className={i < KEY_CARD.shown ? undefined : "hidden-word"}>
              <i>{i + 1}</i>
              {w}
            </span>
          ))}
        </div>
      </div>
    </div>
  );
}

export function SameKey() {
  return (
    <div className="same-key">
      <span className="label-mono">THE SAME KEY WORKS IN</span>
      <ul className="same-key-list">
        {KEY_CARD.sameKey.map((s) => (
          <li key={s.name} className="same-key-row">
            <span aria-hidden="true">{s.icon}</span>
            <div>
              <strong>{s.name}</strong>
              <small>{s.where}</small>
            </div>
            <CheckCircle size={16} weight="fill" aria-hidden="true" />
          </li>
        ))}
      </ul>
    </div>
  );
}
