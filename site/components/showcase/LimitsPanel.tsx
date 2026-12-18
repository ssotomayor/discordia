import { SlidersHorizontal } from "@phosphor-icons/react/ssr";
import { LIMITS, SERVER } from "@/lib/showcase";
import Meter from "./Meter";

export default function LimitsPanel() {
  return (
    <div
      className="card-float limits"
      role="img"
      aria-label={`${SERVER.name}'s file settings: ${LIMITS.map((l) => `${l.label.toLowerCase()} ${l.value}`).join(", ")}.`}
    >
      <div className="limits-head">
        <span>
          <SlidersHorizontal size={19} />
        </span>
        <div>
          <strong>Server settings · Files</strong>
          <small>{SERVER.name} · you&apos;re the operator</small>
        </div>
      </div>
      {LIMITS.map((l) => (
        <div key={l.label} className="limit">
          <div className="limit-row">
            <div>
              <strong>{l.label}</strong>
              <small>{l.hint}</small>
            </div>
            <span>{l.value}</span>
          </div>
          <Meter fill={l.fill} tone="amber" />
        </div>
      ))}
    </div>
  );
}
