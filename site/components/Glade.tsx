import type { CSSProperties } from "react";
import { FIRE, FLIES, GLADE_H, GLADE_W, TWINKLES } from "@/lib/glade";
import type { SpriteName } from "@/lib/sprites";
import { SpriteFrames } from "./Sprite";

// Art pixels, the same grid as public/glade.svg; each gnome's feet rest on the grass line.
const CAST: { name: SpriteName; x: number; y: number }[] = [
  { name: "waver", x: 54, y: 76 },
  { name: "talker", x: 74, y: 80 },
  { name: "flame", x: FIRE.x - 4, y: FIRE.y - 10 },
  { name: "lantern", x: 122, y: 80 },
];

const vars = (v: Record<string, number>) => v as CSSProperties;

export default function Glade() {
  return (
    <div className="glade" role="img" aria-label="Pixel gnomes gathered around a campfire in a moonlit glade, beside a mushroom house">
      <img className="glade-bg" src="/glade.svg" alt="" width={GLADE_W} height={GLADE_H} />
      <svg
        className="glade-live"
        viewBox={`0 0 ${GLADE_W} ${GLADE_H}`}
        shapeRendering="crispEdges"
        aria-hidden="true"
      >
        <defs>
          <radialGradient id="glade-fire">
            <stop offset="0" stopColor="#F2C14E" stopOpacity="0.38" />
            <stop offset="0.5" stopColor="#C4174E" stopOpacity="0.12" />
            <stop offset="1" stopColor="#C4174E" stopOpacity="0" />
          </radialGradient>
        </defs>
        <ellipse className="glade-glow" cx={FIRE.x} cy={FIRE.y - 4} rx="34" ry="22" fill="url(#glade-fire)" />
        {TWINKLES.map((s, i) => (
          <rect key={i} className="twinkle" x={s.x} y={s.y} width="1" height="1" fill={s.fill} style={vars({ "--i": i })} />
        ))}
        {CAST.map(({ name, x, y }) => (
          <g key={name} transform={`translate(${x} ${y})`}>
            <g className={`cast sprite-${name}`}>
              <SpriteFrames name={name} />
            </g>
          </g>
        ))}
        <g transform="translate(24 89)">
          <g className="walker">
            <g className="cast sprite-courier">
              <SpriteFrames name="courier" />
            </g>
          </g>
        </g>
        {FLIES.map((f, i) => (
          <rect key={i} className="firefly" x={f.x} y={f.y} width="1" height="1" style={vars({ "--i": i })} />
        ))}
      </svg>
    </div>
  );
}
