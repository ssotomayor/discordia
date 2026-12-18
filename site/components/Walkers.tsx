import type React from "react";
import type { SpriteName } from "@/lib/sprites";
import Sprite from "./Sprite";

const WALKERS: { sprite: SpriteName; duration: number; delay: number }[] = [
  { sprite: "courier", duration: 38, delay: 0 },
  { sprite: "lantern", duration: 46, delay: -18 },
  { sprite: "botto", duration: 52, delay: -30 },
];

const SHROOMS = [
  [6, 18],
  [23, 14],
  [41, 20],
  [58, 13],
  [77, 17],
  [92, 15],
];

/** The grass along the foot of every page, with gnomes crossing it. */
export default function Walkers() {
  return (
    <div className="grass" aria-hidden="true">
      <div className="grass-strip" />
      {SHROOMS.map(([x, size]) => (
        <span key={x} className="grass-shroom" style={{ left: `${x}%`, fontSize: size }}>
          🍄
        </span>
      ))}
      <div className="walkers">
        {WALKERS.map((w) => (
          <span
            key={w.sprite}
            className="walker"
            style={{ "--walk": `${w.duration}s`, "--walk-delay": `${w.delay}s` } as React.CSSProperties}
          >
            <Sprite name={w.sprite} />
          </span>
        ))}
      </div>
    </div>
  );
}
