import type React from "react";

/** A slider drawn as a picture of one: the replica has no controls. */
export default function Meter({ fill, tone = "accent" }: { fill: number; tone?: "accent" | "amber" }) {
  return (
    <span className={`meter meter-${tone}`} style={{ "--fill": `${fill}%` } as React.CSSProperties}>
      <span className="meter-fill" />
      <span className="meter-knob" />
    </span>
  );
}
