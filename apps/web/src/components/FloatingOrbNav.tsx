"use client";

import Link from "next/link";
import { HeaderAuthButton } from "@/components/HeaderAuthButton";

interface FloatingOrbNavProps {
  active?: "home" | "faq" | "dashboard";
}

export function FloatingOrbNav({ active }: FloatingOrbNavProps) {
  return (
    <nav
      aria-label="Основная навигация"
      className="fixed left-1/2 top-4 z-40 max-w-[calc(100vw-1.5rem)] -translate-x-1/2 sm:top-6"
    >
      <div className="flex items-center gap-1 overflow-x-auto rounded-full border border-[var(--border-strong)] bg-[var(--bg-surface)] p-1.5">
        <Link
          href="/"
          className={`shrink-0 whitespace-nowrap rounded-full px-3.5 py-1.5 font-display text-xs font-medium transition-colors sm:text-sm ${
            active === "home"
              ? "border border-[var(--accent)] bg-[var(--accent-soft)] text-[var(--ink-primary)]"
              : "text-[var(--ink-secondary)] hover:bg-[var(--bg-surface-2)] hover:text-[var(--ink-primary)]"
          }`}
        >
          Главная
        </Link>
        <Link
          href="/faq"
          className={`shrink-0 whitespace-nowrap rounded-full px-3.5 py-1.5 font-display text-xs font-medium transition-colors sm:text-sm ${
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
    </nav>
  );
}
