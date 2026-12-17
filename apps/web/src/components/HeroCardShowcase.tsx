"use client";

import { MouseEvent, useState } from "react";

export function HeroCardShowcase() {
  const [tilt, setTilt] = useState({ rx: -4, ry: 6, gx: 50, gy: 35 });

  function handleMove(e: MouseEvent<HTMLDivElement>) {
    const rect = e.currentTarget.getBoundingClientRect();
    const px = (e.clientX - rect.left) / rect.width;
    const py = (e.clientY - rect.top) / rect.height;
    const ry = (px - 0.5) * 18;
    const rx = -(py - 0.5) * 14;
    setTilt({
      rx,
      ry,
      gx: Math.round(px * 100),
      gy: Math.round(py * 100),
    });
  }

  function handleLeave() {
    setTilt({ rx: -4, ry: 6, gx: 50, gy: 35 });
  }

  return (
    <div
      onMouseMove={handleMove}
      onMouseLeave={handleLeave}
      className="relative mx-auto w-full max-w-md py-4 [perspective:1100px]"
    >
      {/* Ambient aura behind card */}
      <div
        aria-hidden="true"
        className="pointer-events-none absolute -inset-4 rounded-[2.5rem] bg-gradient-to-tr from-[#ff9a76]/25 via-[#f43f8e]/20 to-[#8b5cf6]/25 blur-3xl"
      />

      <div
        className="relative transition-transform duration-200 ease-out"
        style={{
          transform: `rotateX(${tilt.rx}deg) rotateY(${tilt.ry}deg)`,
          transformStyle: "preserve-3d",
        }}
      >
        {/* Main holographic glass card */}
        <div className="glass-card relative overflow-hidden rounded-[2rem] border border-white/15 p-6 shadow-2xl">
          <div
            aria-hidden="true"
            className="pointer-events-none absolute inset-0 opacity-75 transition-opacity"
            style={{
              background: `radial-gradient(320px circle at ${tilt.gx}% ${tilt.gy}%, rgba(255, 190, 160, 0.22), rgba(244, 63, 142, 0.12) 45%, transparent 72%)`,
            }}
          />

          <div className="relative z-10 flex items-center justify-between">
            <div className="flex items-center gap-3">
              <img
                src="/logo.png"
                alt="DiDonate"
                className="h-11 w-11 rounded-2xl shadow-lg shadow-[#f43f8e]/30"
              />
              <div>
                <div className="text-sm font-bold text-white">DiDonate Direct</div>
                <div className="text-[11px] text-white/60">Прямой перевод без посредников</div>
              </div>
            </div>
            <span className="rounded-full border border-[#ff9a76]/40 bg-[#ff9a76]/15 px-3 py-1 text-xs font-bold text-[#ffbfa3]">
              0% комиссия
            </span>
          </div>

          <div className="relative z-10 mt-6 rounded-2xl border border-white/10 bg-[#08060f]/60 p-4">
            <div className="flex items-center justify-between text-[11px] text-white/55">
              <span>Карта стримера (Т-Банк · МИР)</span>
              <span className="text-[#34d399]">● Онлайн</span>
            </div>
            <div className="mt-1.5 font-mono text-lg font-bold tracking-wider text-white sm:text-xl">
              2200 70•• •••• 4819
            </div>
          </div>

          {/* Live OBS alert mini preview */}
          <div className="relative z-10 mt-4 rounded-2xl border border-[#f43f8e]/30 bg-gradient-to-r from-[#ff9a76]/15 via-[#f43f8e]/15 to-[#8b5cf6]/15 p-4">
            <div className="flex items-center justify-between gap-2">
              <div className="flex items-center gap-2">
                <span className="h-2.5 w-2.5 animate-pulse rounded-full bg-[#ff9a76]" />
                <span className="text-xs font-semibold text-white/90">SuperViewer</span>
              </div>
              <span className="text-brand-gradient text-base font-extrabold">+ 500 ₽</span>
            </div>
            <p className="mt-1.5 text-xs leading-relaxed text-white/75">
              «Топовый стрим! Спасибо за контент!»
            </p>
            <div className="mt-2.5 flex items-center justify-between text-[11px] text-white/50">
              <span>Показано в OBS AlertBox + озвучка TTS</span>
              <span className="text-[#a78bfa]">Мгновенно</span>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
