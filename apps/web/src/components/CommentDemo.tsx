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
    <section className="glass-card rounded-3xl p-6 sm:p-8">
      <div className="mb-5 flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-lg font-bold text-white sm:text-xl">
            Конструктор комментария к переводу
          </h2>
          <p className="mt-0.5 text-sm text-white/60">
            Проверьте, как сообщение соберётся под лимит конкретного банка — всё работает прямо в
            браузере
          </p>
        </div>
        <span className="rounded-full border border-[#ff9a76]/35 bg-[#ff9a76]/10 px-3.5 py-1 text-xs font-semibold text-[#ffbfa3]">
          Лимит банка: {formatted.maxChars} симв.
        </span>
      </div>

      <div className="mb-5 flex flex-wrap gap-2">
        {banks.map((bank) => {
          const active = bank.code === activeBank?.code;
          return (
            <button
              key={bank.code}
              type="button"
              onClick={() => setSelectedCode(bank.code)}
              className={`rounded-xl border px-3.5 py-1.5 text-sm font-medium transition ${
                active
                  ? "border-[#f43f8e]/70 bg-gradient-to-r from-[#ff9a76]/20 via-[#f43f8e]/20 to-[#8b5cf6]/20 text-white shadow-sm shadow-[#f43f8e]/20"
                  : "border-white/10 bg-white/5 text-white/70 hover:border-white/25 hover:text-white"
              }`}
            >
              {bank.short_name}
            </button>
          );
        })}
      </div>

      <div className="grid gap-4 sm:grid-cols-2">
        <label className="block">
          <span className="mb-1.5 block text-xs font-medium text-white/60">
            Никнейм (необязательно)
          </span>
          <input
            type="text"
            maxLength={32}
            value={nickname}
            onChange={(e) => setNickname(e.target.value)}
            placeholder="Аноним"
            className="brand-input w-full rounded-xl px-3.5 py-2.5 text-sm"
          />
        </label>

        <label className="block">
          <span className="mb-1.5 block text-xs font-medium text-white/60">
            Сообщение (осталось {formatted.remainingForMessage} симв.)
          </span>
          <input
            type="text"
            value={message}
            onChange={(e) => setMessage(e.target.value)}
            placeholder="Текст для стримера..."
            className="brand-input w-full rounded-xl px-3.5 py-2.5 text-sm"
          />
        </label>
      </div>

      <div className="mt-5 rounded-2xl border border-white/10 bg-[#08060f]/75 p-4">
        <div className="mb-2 flex items-center justify-between text-xs text-white/60">
          <span>Итоговый комментарий к переводу</span>
          <span>
            {formatted.charCount} / {formatted.maxChars}
            {formatted.truncated ? " (обрезано по лимиту)" : ""}
          </span>
        </div>

        <div className="mb-3 h-1.5 w-full overflow-hidden rounded-full bg-white/10">
          <div
            className="h-full rounded-full bg-gradient-to-r from-[#ff9a76] via-[#f43f8e] to-[#8b5cf6] transition-all duration-300"
            style={{ width: `${fillRatio}%` }}
          />
        </div>

        <p className="break-words font-mono text-sm text-[#34d399]">{formatted.text}</p>
        <div className="mt-3 flex justify-end">
          <button
            type="button"
            onClick={handleCopy}
            className="btn-brand rounded-xl px-4 py-2 text-xs font-semibold"
          >
            {copied ? "✓ Скопировано" : "Скопировать комментарий"}
          </button>
        </div>
      </div>
    </section>
  );
}
