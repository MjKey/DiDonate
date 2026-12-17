"use client";

import Link from "next/link";
import { useEffect, useState } from "react";
import { HeaderAuthButton } from "@/components/HeaderAuthButton";

interface FloatingOrbNavProps {
  active?: "home" | "faq" | "dashboard";
}

export function FloatingOrbNav({ active }: FloatingOrbNavProps) {
  const [mobileOpen, setMobileOpen] = useState(false);

  useEffect(() => {
    if (!mobileOpen) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setMobileOpen(false);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [mobileOpen]);

  return (
    <nav
      aria-label="Основная навигация"
      className="fixed left-3 right-3 top-3 z-40 mx-auto max-w-md sm:left-1/2 sm:right-auto sm:top-6 sm:w-auto sm:max-w-[calc(100vw-1.5rem)] sm:-translate-x-1/2"
    >
      {/* Desktop: centered floating pill dock */}
      <div className="hidden items-center gap-1 overflow-x-auto rounded-full border border-[var(--border-strong)] bg-[var(--bg-surface)] p-1.5 sm:flex">
        <Link
          href="/"
          className={`shrink-0 whitespace-nowrap rounded-full px-3.5 py-1.5 font-display text-sm font-medium transition-colors ${
            active === "home"
              ? "border border-[var(--accent)] bg-[var(--accent-soft)] text-[var(--ink-primary)]"
              : "text-[var(--ink-secondary)] hover:bg-[var(--bg-surface-2)] hover:text-[var(--ink-primary)]"
          }`}
        >
          Главная
        </Link>
        <Link
          href="/faq"
          className={`shrink-0 whitespace-nowrap rounded-full px-3.5 py-1.5 font-display text-sm font-medium transition-colors ${
            active === "faq"
              ? "border border-[var(--accent)] bg-[var(--accent-soft)] text-[var(--ink-primary)]"
              : "text-[var(--ink-secondary)] hover:bg-[var(--bg-surface-2)] hover:text-[var(--ink-primary)]"
          }`}
        >
          F.A.Q.
        </Link>
        <a
          href="https://github.com/MjKey/DiDonate/actions"
          target="_blank"
          rel="noopener noreferrer"
          className="shrink-0 whitespace-nowrap rounded-full px-3.5 py-1.5 font-display text-sm font-medium text-[var(--ink-secondary)] transition-colors hover:bg-[var(--bg-surface-2)] hover:text-[var(--ink-primary)]"
        >
          Скачать
        </a>
        <a
          href="https://github.com/MjKey/DiDonate"
          target="_blank"
          rel="noopener noreferrer"
          className="shrink-0 whitespace-nowrap rounded-full px-3.5 py-1.5 font-display text-sm font-medium text-[var(--ink-secondary)] transition-colors hover:bg-[var(--bg-surface-2)] hover:text-[var(--ink-primary)]"
        >
          GitHub
        </a>

        <span
          aria-hidden="true"
          className="mx-1 h-5 w-px shrink-0 bg-[var(--border-subtle)]"
        />

        <HeaderAuthButton pill />
      </div>

      {/* Mobile: compact pill without overflow + dropdown for secondary links */}
      <div className="sm:hidden">
        <div className="flex items-center justify-between gap-1 rounded-full border border-[var(--border-strong)] bg-[var(--bg-surface)] p-1.5">
          <div className="flex min-w-0 items-center gap-1">
            <Link
              href="/"
              onClick={() => setMobileOpen(false)}
              className={`shrink-0 whitespace-nowrap rounded-full px-2.5 py-1.5 font-display text-xs font-medium transition-colors ${
                active === "home"
                  ? "border border-[var(--accent)] bg-[var(--accent-soft)] text-[var(--ink-primary)]"
                  : "text-[var(--ink-secondary)]"
              }`}
            >
              Главная
            </Link>
            <Link
              href="/faq"
              onClick={() => setMobileOpen(false)}
              className={`shrink-0 whitespace-nowrap rounded-full px-2.5 py-1.5 font-display text-xs font-medium transition-colors ${
                active === "faq"
                  ? "border border-[var(--accent)] bg-[var(--accent-soft)] text-[var(--ink-primary)]"
                  : "text-[var(--ink-secondary)]"
              }`}
            >
              F.A.Q.
            </Link>
          </div>

          <div className="flex shrink-0 items-center gap-1">
            <button
              type="button"
              onClick={() => setMobileOpen((prev) => !prev)}
              aria-expanded={mobileOpen}
              aria-controls="mobile-nav-menu"
              className={`rounded-full px-2.5 py-1.5 font-display text-xs font-medium transition-colors ${
                mobileOpen
                  ? "bg-[var(--bg-surface-2)] text-[var(--ink-primary)]"
                  : "text-[var(--ink-secondary)]"
              }`}
            >
              {mobileOpen ? "Закрыть" : "Меню"}
            </button>
            <HeaderAuthButton pill shortLabel />
          </div>
        </div>

        {mobileOpen && (
          <div
            id="mobile-nav-menu"
            className="mt-2 flex flex-col gap-1 rounded-2xl border border-[var(--border-strong)] bg-[var(--bg-surface)] p-2 shadow-xl"
          >
            <Link
              href="/"
              onClick={() => setMobileOpen(false)}
              className={`rounded-xl px-3.5 py-2.5 font-display text-sm font-medium transition-colors ${
                active === "home"
                  ? "bg-[var(--accent-soft)] text-[var(--ink-primary)]"
                  : "text-[var(--ink-secondary)] hover:bg-[var(--bg-surface-2)] hover:text-[var(--ink-primary)]"
              }`}
            >
              Главная
            </Link>
            <Link
              href="/faq"
              onClick={() => setMobileOpen(false)}
              className={`rounded-xl px-3.5 py-2.5 font-display text-sm font-medium transition-colors ${
                active === "faq"
                  ? "bg-[var(--accent-soft)] text-[var(--ink-primary)]"
                  : "text-[var(--ink-secondary)] hover:bg-[var(--bg-surface-2)] hover:text-[var(--ink-primary)]"
              }`}
            >
              F.A.Q.
            </Link>
            <a
              href="https://github.com/MjKey/DiDonate/actions"
              target="_blank"
              rel="noopener noreferrer"
              onClick={() => setMobileOpen(false)}
              className="rounded-xl px-3.5 py-2.5 font-display text-sm font-medium text-[var(--ink-secondary)] transition-colors hover:bg-[var(--bg-surface-2)] hover:text-[var(--ink-primary)]"
            >
              Скачать для Windows
            </a>
            <a
              href="https://github.com/MjKey/DiDonate"
              target="_blank"
              rel="noopener noreferrer"
              onClick={() => setMobileOpen(false)}
              className="rounded-xl px-3.5 py-2.5 font-display text-sm font-medium text-[var(--ink-secondary)] transition-colors hover:bg-[var(--bg-surface-2)] hover:text-[var(--ink-primary)]"
            >
              GitHub
            </a>
          </div>
        )}
      </div>
    </nav>
  );
}
