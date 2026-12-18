import type React from "react";
import type { SpriteName } from "@/lib/sprites";
import Sprite from "./Sprite";

export type Peeker = {
  sprite: SpriteName;
  left?: string;
  right?: string;
  px?: number;
  delay?: number;
  /** Rise from behind the edge and duck again, instead of bobbing on it. */
  peek?: boolean;
};

/** Sprites standing on the top edge of the positioned element they are put in. */
export default function Peekers({ items }: { items: Peeker[] }) {
  return (
    <div className="peekers" aria-hidden="true">
      {items.map((p, i) => (
        <span
          key={i}
          className={p.peek ? "peeker peeker-peek" : "peeker bob"}
          style={{ left: p.left, right: p.right, "--delay": `${p.delay ?? 0}s` } as React.CSSProperties}
        >
          <Sprite name={p.sprite} px={p.px ?? 3} />
        </span>
      ))}
    </div>
  );
}
