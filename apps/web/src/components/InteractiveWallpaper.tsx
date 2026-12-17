"use client";

import { useEffect, useRef } from "react";

interface Particle {
  x: number;
  y: number;
  vx: number;
  vy: number;
  radius: number;
  color: string;
  alpha: number;
}

interface Ripple {
  x: number;
  y: number;
  radius: number;
  maxRadius: number;
  alpha: number;
}

interface AuroraOrb {
  baseX: number;
  baseY: number;
  radiusRatio: number;
  color: string;
  speedX: number;
  speedY: number;
  phase: number;
}

const PALETTE = ["#FF9A76", "#F43F8E", "#8B5CF6", "#FB7185", "#C084FC"];

const ORBS: AuroraOrb[] = [
  {
    baseX: 0.18,
    baseY: 0.22,
    radiusRatio: 0.48,
    color: "rgba(255, 154, 118, 0.16)",
    speedX: 0.00028,
    speedY: 0.00021,
    phase: 0.4,
  },
  {
    baseX: 0.82,
    baseY: 0.26,
    radiusRatio: 0.52,
    color: "rgba(244, 63, 142, 0.15)",
    speedX: 0.00023,
    speedY: 0.00031,
    phase: 1.9,
  },
  {
    baseX: 0.54,
    baseY: 0.78,
    radiusRatio: 0.56,
    color: "rgba(139, 92, 246, 0.17)",
    speedX: 0.00019,
    speedY: 0.00025,
    phase: 3.6,
  },
  {
    baseX: 0.15,
    baseY: 0.82,
    radiusRatio: 0.4,
    color: "rgba(251, 113, 133, 0.11)",
    speedX: 0.00026,
    speedY: 0.00018,
    phase: 5.1,
  },
];

export function InteractiveWallpaper() {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const motionQuery = window.matchMedia("(prefers-reduced-motion: reduce)");
    let reduceMotion = motionQuery.matches;

    let width = window.innerWidth;
    let height = window.innerHeight;
    let dpr = Math.min(window.devicePixelRatio || 1, 2);

    const pointer = {
      x: width * 0.5,
      y: height * 0.32,
      targetX: width * 0.5,
      targetY: height * 0.32,
      active: false,
    };

    const ripples: Ripple[] = [];
    let particles: Particle[] = [];

    function initParticles() {
      const count = width < 768 ? 22 : 44;
      particles = Array.from({ length: count }, (_, idx) => ({
        x: Math.random() * width,
        y: Math.random() * height,
        vx: (Math.random() - 0.5) * 0.36,
        vy: (Math.random() - 0.5) * 0.36,
        radius: 1.3 + Math.random() * 2.1,
        color: PALETTE[idx % PALETTE.length],
        alpha: 0.25 + Math.random() * 0.45,
      }));
    }

    function resize() {
      width = window.innerWidth;
      height = window.innerHeight;
      dpr = Math.min(window.devicePixelRatio || 1, 2);
      if (!canvas) return;
      canvas.width = Math.floor(width * dpr);
      canvas.height = Math.floor(height * dpr);
      canvas.style.width = `${width}px`;
      canvas.style.height = `${height}px`;
      ctx?.setTransform(dpr, 0, 0, dpr, 0, 0);
      initParticles();
    }

    function drawFrame(now: number, animate: boolean) {
      if (!ctx) return;
      ctx.clearRect(0, 0, width, height);

      // Deep plum-obsidian base gradient
      const bgGrad = ctx.createLinearGradient(0, 0, width, height);
      bgGrad.addColorStop(0, "#07050c");
      bgGrad.addColorStop(0.5, "#0b0715");
      bgGrad.addColorStop(1, "#090611");
      ctx.fillStyle = bgGrad;
      ctx.fillRect(0, 0, width, height);

      const minDim = Math.max(width, height);
      const scrollOffset = (window.scrollY || 0) * 0.06;

      // Smooth pointer tracking
      pointer.x += (pointer.targetX - pointer.x) * 0.07;
      pointer.y += (pointer.targetY - pointer.y) * 0.07;

      // Drifting aurora mesh clouds
      ctx.globalCompositeOperation = "screen";
      for (const orb of ORBS) {
        const cx =
          width * orb.baseX +
          (animate ? Math.sin(now * orb.speedX + orb.phase) * width * 0.08 : 0);
        const cy =
          height * orb.baseY -
          (scrollOffset % (height * 0.35)) +
          (animate ? Math.cos(now * orb.speedY + orb.phase) * height * 0.08 : 0);
        const r = minDim * orb.radiusRatio;
        const grad = ctx.createRadialGradient(cx, cy, 0, cx, cy, r);
        grad.addColorStop(0, orb.color);
        grad.addColorStop(0.55, orb.color.replace(/[\d.]+\)$/, "0.05)"));
        grad.addColorStop(1, "rgba(0, 0, 0, 0)");
        ctx.fillStyle = grad;
        ctx.beginPath();
        ctx.arc(cx, cy, r, 0, Math.PI * 2);
        ctx.fill();
      }

      // Cursor interactive aurora glow
      if (!reduceMotion) {
        const cursorRadius = Math.min(340, minDim * 0.36);
        const cursorGrad = ctx.createRadialGradient(
          pointer.x,
          pointer.y,
          0,
          pointer.x,
          pointer.y,
          cursorRadius
        );
        cursorGrad.addColorStop(0, pointer.active ? "rgba(255, 154, 118, 0.14)" : "rgba(244, 63, 142, 0.08)");
        cursorGrad.addColorStop(0.45, "rgba(244, 63, 142, 0.06)");
        cursorGrad.addColorStop(1, "rgba(139, 92, 246, 0)");
        ctx.fillStyle = cursorGrad;
        ctx.beginPath();
        ctx.arc(pointer.x, pointer.y, cursorRadius, 0, Math.PI * 2);
        ctx.fill();
      }

      // Click ripple waves
      for (let i = ripples.length - 1; i >= 0; i--) {
        const rip = ripples[i];
        rip.radius += 4.2;
        rip.alpha *= 0.94;
        if (rip.alpha <= 0.015 || rip.radius >= rip.maxRadius) {
          ripples.splice(i, 1);
          continue;
        }
        ctx.strokeStyle = `rgba(255, 154, 118, ${rip.alpha.toFixed(3)})`;
        ctx.lineWidth = 1.4;
        ctx.beginPath();
        ctx.arc(rip.x, rip.y, rip.radius, 0, Math.PI * 2);
        ctx.stroke();
      }

      // Floating glowing particles & proximity threads
      ctx.globalCompositeOperation = "source-over";
      const linkDist = width < 768 ? 90 : 125;

      for (let i = 0; i < particles.length; i++) {
        const p = particles[i];
        if (animate) {
          const dx = p.x - pointer.x;
          const dy = p.y - pointer.y;
          const dist = Math.hypot(dx, dy);
          if (pointer.active && dist > 1 && dist < 150) {
            const push = ((150 - dist) / 150) * 0.06;
            p.vx += (dx / dist) * push;
            p.vy += (dy / dist) * push;
          }

          p.vx *= 0.992;
          p.vy *= 0.992;
          const speed = Math.hypot(p.vx, p.vy);
          if (speed > 1.2) {
            p.vx = (p.vx / speed) * 1.2;
            p.vy = (p.vy / speed) * 1.2;
          } else if (speed < 0.12) {
            p.vx += (Math.random() - 0.5) * 0.04;
            p.vy += (Math.random() - 0.5) * 0.04;
          }

          p.x += p.vx;
          p.y += p.vy;
          if (p.x < -10) p.x = width + 10;
          if (p.x > width + 10) p.x = -10;
          if (p.y < -10) p.y = height + 10;
          if (p.y > height + 10) p.y = -10;
        }

        // Draw subtle constellation lines
        for (let j = i + 1; j < particles.length; j++) {
          const q = particles[j];
          const d = Math.hypot(p.x - q.x, p.y - q.y);
          if (d < linkDist) {
            const lineAlpha = (1 - d / linkDist) * 0.12;
            ctx.strokeStyle = `rgba(244, 63, 142, ${lineAlpha.toFixed(3)})`;
            ctx.lineWidth = 0.8;
            ctx.beginPath();
            ctx.moveTo(p.x, p.y);
            ctx.lineTo(q.x, q.y);
            ctx.stroke();
          }
        }

        ctx.globalAlpha = p.alpha;
        ctx.fillStyle = p.color;
        ctx.beginPath();
        ctx.arc(p.x, p.y, p.radius, 0, Math.PI * 2);
        ctx.fill();
      }
      ctx.globalAlpha = 1;
    }

    resize();

    let rafId = 0;
    let running = !reduceMotion && !document.hidden;

    const loop = (now: number) => {
      if (!running) return;
      drawFrame(now, true);
      rafId = window.requestAnimationFrame(loop);
    };

    if (running) {
      rafId = window.requestAnimationFrame(loop);
    } else {
      drawFrame(0, false);
    }

    const onPointerMove = (e: PointerEvent) => {
      pointer.targetX = e.clientX;
      pointer.targetY = e.clientY;
      pointer.active = true;
    };

    const onPointerDown = (e: PointerEvent) => {
      if (reduceMotion) return;
      ripples.push({
        x: e.clientX,
        y: e.clientY,
        radius: 6,
        maxRadius: 150,
        alpha: 0.34,
      });
      if (ripples.length > 5) ripples.shift();
    };

    const onVisibility = () => {
      if (document.hidden) {
        running = false;
        window.cancelAnimationFrame(rafId);
      } else if (!reduceMotion) {
        running = true;
        rafId = window.requestAnimationFrame(loop);
      }
    };

    const onMotionChange = (e: MediaQueryListEvent) => {
      reduceMotion = e.matches;
      if (reduceMotion) {
        running = false;
        window.cancelAnimationFrame(rafId);
        drawFrame(0, false);
      } else if (!document.hidden) {
        running = true;
        rafId = window.requestAnimationFrame(loop);
      }
    };

    window.addEventListener("resize", resize);
    window.addEventListener("pointermove", onPointerMove, { passive: true });
    window.addEventListener("pointerdown", onPointerDown, { passive: true });
    document.addEventListener("visibilitychange", onVisibility);
    motionQuery.addEventListener("change", onMotionChange);

    return () => {
      running = false;
      window.cancelAnimationFrame(rafId);
      window.removeEventListener("resize", resize);
      window.removeEventListener("pointermove", onPointerMove);
      window.removeEventListener("pointerdown", onPointerDown);
      document.removeEventListener("visibilitychange", onVisibility);
      motionQuery.removeEventListener("change", onMotionChange);
    };
  }, []);

  return (
    <div aria-hidden="true" className="pointer-events-none fixed inset-0 -z-10 overflow-hidden">
      <canvas ref={canvasRef} className="block h-full w-full" />
      <div className="bg-dot-grid absolute inset-0 opacity-60 [mask-image:radial-gradient(ellipse_at_center,black_30%,transparent_85%)]" />
      <div className="pointer-events-none absolute inset-0 bg-[radial-gradient(circle_at_top,transparent_35%,rgba(6,4,12,0.75)_100%)]" />
    </div>
  );
}
