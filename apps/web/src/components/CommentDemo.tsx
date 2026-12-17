"use client";

import { useMemo, useState } from "react";
import { BankOption, formatDonationComment } from "@/lib/comment";

interface CommentDemoProps {
  banks: BankOption[];
}

export function CommentDemo({ banks }: CommentDemoProps) {
  const [selectedCode, setSelectedCode] = useState<string>(banks[0]?.code ?? "tbank");
  const [nickname, setNickname] = useState<string>("SuperViewer");
  const [message, setMessage] = useState<string>("Удачи на стриме!");
  const [copied, setCopied] = useState<boolean>(false);

  const activeBank = useMemo(
    () => banks.find((b) => b.code === selectedCode) ?? banks[0],
    [banks, selectedCode]
  );

  const formatted = useMemo(
    () =>
      formatDonationComment({
        nickname,
        message,
        maxChars: activeBank?.max_comment_length ?? 140,
      }),
    [nickname, message, activeBank]
  );

  const fillRatio = Math.min(100, Math.round((formatted.charCount / formatted.maxChars) * 100));

  async function handleCopy() {
    try {
      await navigator.clipboard.writeText(formatted.text);
      setCopied(true);
      setTimeout(() => setCopied(false), 1800);
    } catch {
      setCopied(false);
    }
  }

  return (
    <section className="surface p-4 sm:p-6">
      <div className="mb-4 flex flex-wrap items-baseline justify-between gap-2 border-b border-[var(--border-subtle)] pb-3.5">
        <h2 className="font-display text-base font-semibold text-[var(--ink-primary)] sm:text-lg">
          Конструктор комментария к переводу
        </h2>
        <span className="tabular-mono text-xs text-[var(--ink-secondary)]">
          Лимит банка: {formatted.maxChars} симв.
        </span>
      </div>

      <div className="mb-4 flex flex-wrap gap-2">
        {banks.map((bank) => {
          const active = bank.code === activeBank?.code;
          return (
            <button
              key={bank.code}
              type="button"
              onClick={() => setSelectedCode(bank.code)}
              className={`rounded-lg border px-3 py-1.5 text-xs font-medium transition-colors sm:text-sm ${
                active
                  ? "border-[var(--accent)] bg-[var(--accent-soft)] text-[var(--ink-primary)]"
                  : "border-[var(--border-subtle)] bg-[var(--bg-surface-2)] text-[var(--ink-secondary)] hover:border-[var(--border-strong)] hover:text-[var(--ink-primary)]"
              }`}
            >
              {bank.short_name}
            </button>
          );
        })}
      </div>

      <div className="grid gap-3.5 sm:grid-cols-2">
        <label className="block min-w-0">
          <span className="mb-1.5 block text-xs text-[var(--ink-muted)]">
            Никнейм (необязательно)
          </span>
          <input
            type="text"
            maxLength={32}
            value={nickname}
            onChange={(e) => setNickname(e.target.value)}
            placeholder="Аноним"
            className="field w-full px-3.5 py-2.5 text-base sm:text-sm"
          />
        </label>

        <label className="block min-w-0">
          <span className="mb-1.5 block text-xs text-[var(--ink-muted)]">
            Сообщение (осталось {formatted.remainingForMessage} симв.)
          </span>
          <input
            type="text"
            value={message}
            onChange={(e) => setMessage(e.target.value)}
            placeholder="Текст для стримера..."
            className="field w-full px-3.5 py-2.5 text-base sm:text-sm"
          />
        </label>
      </div>

      <div className="mt-4 border-t border-[var(--border-subtle)] pt-4">
        <div className="mb-2 flex items-center justify-between text-xs text-[var(--ink-muted)]">
          <span>Итоговый комментарий для перевода</span>
          <span className="tabular-mono">
            {formatted.charCount} / {formatted.maxChars}
            {formatted.truncated ? " (обрезано)" : ""}
          </span>
        </div>

        <div className="mb-3 h-1 w-full overflow-hidden rounded-full bg-[var(--bg-surface-2)]">
          <div
            className="h-full rounded-full bg-[var(--accent)] transition-[width] duration-200"
            style={{ width: `${fillRatio}%` }}
          />
        </div>

        <div className="surface-well flex flex-col gap-3 px-3.5 py-3 sm:flex-row sm:items-center sm:justify-between">
          <p className="tabular-mono min-w-0 flex-1 break-words text-xs text-[var(--ok)] sm:text-sm">
            {formatted.text}
          </p>
          <button
            type="button"
            onClick={handleCopy}
            className="btn-primary w-full shrink-0 px-3.5 py-2 text-xs sm:w-auto"
          >
            {copied ? "Скопировано" : "Копировать"}
          </button>
        </div>
      </div>
    </section>
  );
}
