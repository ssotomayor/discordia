"use client";

import { usePathname } from "next/navigation";
import { useEffect } from "react";

/** Marks each `[data-inview]` region while it is on screen; animations run only under `.in-view`. */
export default function InView() {
  const path = usePathname();

  useEffect(() => {
    const io = new IntersectionObserver(
      (entries) => {
        for (const e of entries) e.target.classList.toggle("in-view", e.isIntersecting);
      },
      { rootMargin: "120px 0px" },
    );
    document.querySelectorAll("[data-inview]").forEach((el) => io.observe(el));
    return () => io.disconnect();
  }, [path]);

  return null;
}
