"use client";

import { useLayoutEffect, useRef, type ReactNode } from "react";

/** Scales its child down to the width it has, and takes the scaled height, so a fixed-size picture fits. */
export default function Fit({ children, className }: { children: ReactNode; className?: string }) {
  const outer = useRef<HTMLDivElement>(null);
  const inner = useRef<HTMLDivElement>(null);

  useLayoutEffect(() => {
    const o = outer.current;
    const i = inner.current;
    if (!o || !i) return;
    const fit = () => {
      if (!o.clientWidth || !i.offsetWidth) return;
      const scale = Math.min(1, o.clientWidth / i.offsetWidth);
      i.style.setProperty("--fit", String(scale));
      o.style.height = `${i.offsetHeight * scale}px`;
    };
    const ro = new ResizeObserver(fit);
    ro.observe(o);
    ro.observe(i);
    return () => ro.disconnect();
  }, []);

  return (
    <div ref={outer} className={`fit${className ? ` ${className}` : ""}`}>
      <div ref={inner} className="fit-inner">
        {children}
      </div>
    </div>
  );
}
