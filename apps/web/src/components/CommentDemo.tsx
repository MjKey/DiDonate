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
    <section className="rounded-2xl border border-slate-800 bg-slate-900/70 p-6 shadow-xl">
      <div className="mb-4 flex flex-wrap items-center justify-between gap-2">
        <div>
          <h2 className="text-lg font-semibold text-white">Предпросмотр генерации комментария</h2>
          <p className="text-sm text-slate-400">
            Сборка работает 100% локально в браузере (Zero-Knowledge)
          </p>
        </div>
        <span className="rounded-full border border-cyan-500/30 bg-cyan-500/10 px-3 py-1 text-xs font-medium text-cyan-300">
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
              className={`rounded-xl border px-3 py-1.5 text-sm font-medium transition ${
                active
                  ? "border-violet-400 bg-violet-500/20 text-white"
                  : "border-slate-700 bg-slate-950/60 text-slate-300 hover:border-slate-600"
              }`}
            >
              {bank.short_name}
            </button>
          );
        })}
      </div>

      <div className="grid gap-4 sm:grid-cols-2">
        <label className="block">
          <span className="mb-1.5 block text-xs font-medium text-slate-400">
            Никнейм (необязательно)
          </span>
          <input
            type="text"
            maxLength={32}
            value={nickname}
            onChange={(e) => setNickname(e.target.value)}
            placeholder="Аноним"
            className="w-full rounded-xl border border-slate-700 bg-slate-950 px-3.5 py-2.5 text-sm text-white outline-none focus:border-violet-500"
          />
        </label>

        <label className="block">
          <span className="mb-1.5 block text-xs font-medium text-slate-400">
            Сообщение (осталось {formatted.remainingForMessage} симв.)
          </span>
          <input
            type="text"
            value={message}
            onChange={(e) => setMessage(e.target.value)}
            placeholder="Текст для стримера..."
            className="w-full rounded-xl border border-slate-700 bg-slate-950 px-3.5 py-2.5 text-sm text-white outline-none focus:border-violet-500"
          />
        </label>
      </div>

      <div className="mt-4 rounded-xl border border-slate-800 bg-slate-950/90 p-4">
        <div className="mb-2 flex items-center justify-between text-xs text-slate-400">
          <span>Итоговый комментарий к переводу</span>
          <span>
            {formatted.charCount} / {formatted.maxChars}
            {formatted.truncated ? " (обрезано по лимиту)" : ""}
          </span>
        </div>
        <p className="break-words font-mono text-sm text-emerald-300">{formatted.text}</p>
        <div className="mt-3 flex justify-end">
          <button
            type="button"
            onClick={handleCopy}
            className="rounded-lg bg-violet-600 px-3.5 py-1.5 text-xs font-semibold text-white transition hover:bg-violet-500"
          >
            {copied ? "✓ Скопировано" : "Скопировать комментарий"}
          </button>
        </div>
      </div>
    </section>
  );
}
