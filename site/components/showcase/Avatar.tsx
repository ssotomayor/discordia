import type React from "react";
import Sprite from "@/components/Sprite";
import { PEOPLE, type PersonId } from "@/lib/showcase";

type Props = {
  who: PersonId;
  size: number;
  status?: boolean;
  /** The surface the status dot sits on, so its ring cuts it out. */
  ring?: string;
};

export default function Avatar({ who, size, status, ring }: Props) {
  const p = PEOPLE[who];
  const style = { "--size": `${size}px`, "--tile": p.tile, ...(ring ? { "--ring": ring } : {}) } as React.CSSProperties;
  return (
    <span className={`avatar avatar-${p.sprite}`} style={style}>
      <span className="avatar-clip">
        <Sprite name={p.sprite} />
      </span>
      {status ? <span className="avatar-dot" /> : null}
    </span>
  );
}
