"use client";

import { useEffect, useRef } from "react";

export function StudioAmbient() {
  const layerRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    const el = layerRef.current;
    if (!el) return;

    const motionQuery = window.matchMedia("(prefers-reduced-motion: reduce)");
    if (motionQuery.matches) return;

    let rafId = 0;
    let nextX = 64;
    let nextY = 18;

    const apply = () => {
      rafId = 0;
      el.style.setProperty("--px", `${nextX.toFixed(1)}%`);
      el.style.setProperty("--py", `${nextY.toFixed(1)}%`);
    };

    const onPointerMove = (e: PointerEvent) => {
      nextX = (e.clientX / Math.max(1, window.innerWidth)) * 100;
      nextY = (e.clientY / Math.max(1, window.innerHeight)) * 100;
      if (!rafId) {
        rafId = window.requestAnimationFrame(apply);
      }
    };

    window.addEventListener("pointermove", onPointerMove, { passive: true });
    return () => {
      window.removeEventListener("pointermove", onPointerMove);
      if (rafId) window.cancelAnimationFrame(rafId);
    };
  }, []);

  return (
    <div
      ref={layerRef}
      aria-hidden="true"
      className="studio-ambient pointer-events-none fixed inset-0 z-0"
    />
  );
}
