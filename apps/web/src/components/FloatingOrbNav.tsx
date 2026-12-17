"use client";

import Link from "next/link";
import { useEffect, useState } from "react";
import { HeaderAuthButton } from "@/components/HeaderAuthButton";

interface FloatingOrbNavProps {
  active?: "home" | "faq" | "dashboard";
}

export function FloatingOrbNav({ active }: FloatingOrbNavProps) {
  const [open, setOpen] = useState(true);

  useEffect(() => {
    if (window.innerWidth < 768) {
      setOpen(false);
    }

    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setOpen(false);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  return (
    <nav
      aria-label="Основная навигация"
      className="fixed left-4 top-4 z-40 flex items-center gap-2.5 sm:left-6 sm:top-6"
    >
      <button
        type="button"
        aria-expanded={open}
        aria-controls="orb-nav-rail"
        aria-label={open ? "Свернуть меню" : "Открыть меню"}
        title={open ? "Свернуть меню" : "Открыть меню DiDonate"}
        onClick={() => setOpen((prev) => !prev)}
        className="group relative flex h-14 w-14 shrink-0 items-center justify-center rounded-full border-2 border-[var(--bg-surface)] bg-[var(--bg-contrast)] shadow-[0_12px_28px_-10px_rgba(22,20,30,0.42)] transition-transform duration-150 hover:scale-[1.05]"
      >
        <img
          src="/logo.png"
          alt="DiDonate"
          className="h-9 w-9 rounded-full"
        />
      </button>

      {open && (
        <div
          id="orb-nav-rail"
          className="orb-rail-enter flex max-w-[calc(100vw-5.75rem)] items-center gap-1 overflow-x-auto rounded-full border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-1.5 shadow-[0_16px_38px_-18px_rgba(22,20,30,0.22)]"
        >
          <Link
            href="/"
            className={`shrink-0 whitespace-nowrap rounded-full px-3.5 py-1.5 font-display text-xs font-medium transition-colors sm:text-sm ${
              active === "home"
                ? "bg-[var(--bg-contrast)] text-[var(--ink-on-dark)]"
                : "text-[var(--ink-secondary)] hover:bg-[var(--bg-surface-2)] hover:text-[var(--ink-primary)]"
            }`}
          >
            Главная
          </Link>
          <Link
            href="/faq"
            className={`shrink-0 whitespace-nowrap rounded-full px-3.5 py-1.5 font-display text-xs font-medium transition-colors sm:text-sm ${
              active === "faq"
                ? "bg-[var(--bg-contrast)] text-[var(--ink-on-dark)]"
                : "text-[var(--ink-secondary)] hover:bg-[var(--bg-surface-2)] hover:text-[var(--ink-primary)]"
            }`}
          >
            F.A.Q.
          </Link>
          <a
            href="https://github.com/MjKey/DiDonate/actions"
            target="_blank"
            rel="noopener noreferrer"
            className="shrink-0 whitespace-nowrap rounded-full px-3.5 py-1.5 font-display text-xs font-medium text-[var(--ink-secondary)] transition-colors hover:bg-[var(--bg-surface-2)] hover:text-[var(--ink-primary)] sm:text-sm"
          >
            Скачать
          </a>
          <a
            href="https://github.com/MjKey/DiDonate"
            target="_blank"
            rel="noopener noreferrer"
            className="shrink-0 whitespace-nowrap rounded-full px-3.5 py-1.5 font-display text-xs font-medium text-[var(--ink-secondary)] transition-colors hover:bg-[var(--bg-surface-2)] hover:text-[var(--ink-primary)] sm:text-sm"
          >
            GitHub
          </a>

          <span
            aria-hidden="true"
            className="mx-1 h-5 w-px shrink-0 bg-[var(--border-subtle)]"
          />

          <HeaderAuthButton pill />
        </div>
      )}
    </nav>
  );
}
