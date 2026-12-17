import Link from "next/link";

interface SiteFooterProps {
  banksCount?: number;
}

export function SiteFooter({ banksCount }: SiteFooterProps) {
  return (
    <footer className="mt-auto border-t border-[var(--border-subtle)] bg-[var(--bg-canvas)]">
      <div className="mx-auto flex max-w-6xl flex-wrap items-center justify-between gap-4 px-5 py-6 text-xs text-[var(--ink-muted)]">
        <div className="flex flex-wrap items-center gap-3">
          <img
            src="/logo.png"
            alt="DiDonate"
            className="h-6 w-6 rounded-full border border-[var(--border-subtle)] bg-[var(--bg-contrast)] p-0.5"
          />
          <span className="font-semibold text-[var(--ink-primary)]">DiDonate</span>
          <span>Прямые переводы на карту без комиссий</span>
          {typeof banksCount === "number" && <span>Банков в системе: {banksCount}</span>}
        </div>

        <div className="flex flex-wrap items-center gap-5">
          <Link
            href="/faq"
            className="text-[var(--ink-secondary)] transition-colors hover:text-[var(--accent)]"
          >
            F.A.Q. и безопасность
          </Link>
          <Link
            href="/dashboard"
            className="text-[var(--ink-secondary)] transition-colors hover:text-[var(--accent)]"
          >
            Личный кабинет
          </Link>
          <a
            href="https://github.com/MjKey/DiDonate"
            target="_blank"
            rel="noopener noreferrer"
            className="text-[var(--ink-secondary)] transition-colors hover:text-[var(--accent)]"
          >
            Открытый код
          </a>
        </div>
      </div>
    </footer>
  );
}
