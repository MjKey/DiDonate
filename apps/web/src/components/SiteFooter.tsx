import Link from "next/link";

interface SiteFooterProps {
  banksCount?: number;
}

export function SiteFooter({ banksCount }: SiteFooterProps) {
  return (
    <footer className="mt-auto border-t border-[var(--border-subtle)] bg-[var(--bg-canvas)]">
      <div className="mx-auto flex max-w-6xl flex-col gap-4 px-4 py-6 text-xs text-[var(--ink-muted)] sm:flex-row sm:flex-wrap sm:items-center sm:justify-between sm:px-5">
        <div className="flex flex-wrap items-center gap-x-3 gap-y-1.5">
          <img
            src="/logo.png"
            alt="DiDonate"
            className="h-6 w-6 rounded-full border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-0.5"
          />
          <span className="font-semibold text-[var(--ink-primary)]">DiDonate</span>
          <span>Прямые переводы на карту без комиссий</span>
          {typeof banksCount === "number" && <span>Банков в системе: {banksCount}</span>}
        </div>

        <div className="flex flex-wrap items-center gap-x-5 gap-y-2">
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
