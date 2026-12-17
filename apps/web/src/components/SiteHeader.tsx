import Link from "next/link";
import { HeaderAuthButton } from "@/components/HeaderAuthButton";

interface SiteHeaderProps {
  active?: "home" | "faq" | "dashboard";
}

export function SiteHeader({ active }: SiteHeaderProps) {
  return (
    <header className="sticky top-0 z-30 border-b border-[var(--border-subtle)] bg-[var(--bg-canvas)]">
      <div className="mx-auto flex max-w-6xl flex-wrap items-center justify-between gap-4 px-5 py-3.5">
        <Link href="/" className="flex items-center gap-3">
          <img
            src="/logo.png"
            alt="DiDonate"
            className="h-9 w-9 rounded-lg border border-[var(--border-subtle)]"
          />
          <span className="font-display text-lg font-bold tracking-tight text-[var(--ink-primary)]">
            DiDonate
          </span>
        </Link>

        <nav className="flex flex-wrap items-center gap-1 sm:gap-2">
          <Link
            href="/"
            className={`rounded-lg px-3 py-1.5 text-sm font-medium transition-colors ${
              active === "home"
                ? "bg-[var(--bg-surface-2)] text-[var(--ink-primary)]"
                : "text-[var(--ink-secondary)] hover:text-[var(--ink-primary)]"
            }`}
          >
            Главная
          </Link>
          <Link
            href="/faq"
            className={`rounded-lg px-3 py-1.5 text-sm font-medium transition-colors ${
              active === "faq"
                ? "bg-[var(--bg-surface-2)] text-[var(--ink-primary)]"
                : "text-[var(--ink-secondary)] hover:text-[var(--ink-primary)]"
            }`}
          >
            F.A.Q.
          </Link>
          <a
            href="https://github.com/MjKey/DiDonate/actions"
            target="_blank"
            rel="noopener noreferrer"
            className="rounded-lg px-3 py-1.5 text-sm font-medium text-[var(--ink-secondary)] transition-colors hover:text-[var(--ink-primary)]"
          >
            Скачать
          </a>
          <a
            href="https://github.com/MjKey/DiDonate"
            target="_blank"
            rel="noopener noreferrer"
            className="hidden rounded-lg px-3 py-1.5 text-sm font-medium text-[var(--ink-secondary)] transition-colors hover:text-[var(--ink-primary)] sm:inline-block"
          >
            GitHub
          </a>
          <div className="pl-2">
            <HeaderAuthButton />
          </div>
        </nav>
      </div>
    </header>
  );
}
