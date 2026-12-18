import type React from "react";
import { PALETTE, SPRITES, type SpriteName } from "@/lib/sprites";

type Run = { x: number; y: number; w: number; fill: string };

// Rows merge into horizontal runs so a 16x16 frame is a few dozen rects, not 256.
function runs(frame: string[]): Run[] {
  const out: Run[] = [];
  frame.forEach((row, y) => {
    let x = 0;
    while (x < row.length) {
      const c = row[x];
      let end = x + 1;
      while (end < row.length && row[end] === c) end++;
      if (c !== ".") out.push({ x, y, w: end - x, fill: PALETTE[c] });
      x = end;
    }
  });
  return out;
}

function byColour(frame: Run[]): Map<string, string> {
  const paths = new Map<string, string>();
  for (const r of frame) paths.set(r.fill, `${paths.get(r.fill) ?? ""}M${r.x} ${r.y}h${r.w}v1h-${r.w}z`);
  return paths;
}

const NAMES = Object.keys(SPRITES) as SpriteName[];

/** Every frame once, in the layout; each sprite on the page is two `<use>`s of it, or the page runs to megabytes. */
export function SpriteSheet() {
  return (
    <svg className="sprite-sheet" width="0" height="0" aria-hidden="true" focusable="false">
      <defs>
        {NAMES.flatMap((name) =>
          SPRITES[name].map((frame, i) => (
            <g key={`${name}-${i}`} id={`spr-${name}-${i + 1}`}>
              {[...byColour(runs(frame))].map(([fill, d]) => (
                <path key={fill} d={d} fill={fill} />
              ))}
            </g>
          )),
        )}
      </defs>
    </svg>
  );
}

type Props = {
  name: SpriteName;
  /** Screen pixels per art pixel. */
  px?: number;
  className?: string;
};

export default function Sprite({ name, px, className }: Props) {
  const frames = SPRITES[name];
  const w = frames[0][0].length;
  const h = frames[0].length;
  return (
    <span
      className={`sprite sprite-${name}${className ? ` ${className}` : ""}`}
      style={px ? ({ "--px": `${px}px` } as React.CSSProperties) : undefined}
      aria-hidden="true"
    >
      <svg viewBox={`0 0 ${w} ${h}`} width={w} height={h} shapeRendering="crispEdges">
        {frames.map((_, i) => (
          <use key={i} className={`f f${i + 1}`} href={`#spr-${name}-${i + 1}`} />
        ))}
      </svg>
    </span>
  );
}
