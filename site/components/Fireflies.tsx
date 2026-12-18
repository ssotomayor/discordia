import type React from "react";
import { seeded } from "@/lib/seeded";

/** Phones draw only the first eight (globals.css). */
export default function Fireflies({ count, seed }: { count: number; seed: number }) {
  const r = seeded(seed);
  const flies = Array.from({ length: count }, () => {
    const drift = 6 + r() * 5;
    return {
      "--x": `${Math.round(8 + r() * 80)}%`,
      "--y": `${Math.round(6 + r() * 82)}%`,
      "--size": `${3 + Math.floor(r() * 3)}px`,
      "--drift": `${drift.toFixed(1)}s`,
      "--glow": `${(drift / 3).toFixed(1)}s`,
      "--delay": `${(r() * 6).toFixed(1)}s`,
    } as React.CSSProperties;
  });
  return (
    <div className="fireflies" aria-hidden="true">
      {flies.map((style, i) => (
        <span key={i} style={style} />
      ))}
    </div>
  );
}
