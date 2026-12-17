"use client";

import Link from "next/link";
import { useRouter } from "next/navigation";
import { useEffect, useMemo, useState } from "react";
import {
  DEFAULT_COMMENT_PREFIX,
  formatDonationComment,
  paymentSystemLabel,
} from "@/lib/comment";
import { buildDonateHash, generateQrDataUrl, parseDonateHash } from "@/lib/qr";
import { PublicPageResponse } from "@/lib/types";

interface DonatePageClientProps {
  data: PublicPageResponse;
}

export function DonatePageClient({ data }: DonatePageClientProps) {
  const router = useRouter();
  const { streamer, page, payment_methods: methods } = data;
  const accent = page.theme_json?.accent || "#F43F8E";

  const [selectedMethodId, setSelectedMethodId] = useState<string>(methods[0]?.id ?? "");
  const [nickname, setNickname] = useState<string>("");
  const [message, setMessage] = useState<string>("");
  const [mobileMode, setMobileMode] = useState<boolean>(false);
  const [qrDataUrl, setQrDataUrl] = useState<string>("");
  const [copiedCard, setCopiedCard] = useState<boolean>(false);
  const [copiedComment, setCopiedComment] = useState<boolean>(false);

  useEffect(() => {
    const parsed = parseDonateHash(window.location.hash);
    if (parsed.isMobileQr) {
      setMobileMode(true);
      if (parsed.bankId) {
        const matched = methods.find(
          (m) => m.id === parsed.bankId || m.bank_code === parsed.bankId
        );
        if (matched) setSelectedMethodId(matched.id);
      }
      if (parsed.nick) setNickname(parsed.nick);
      if (parsed.msg) setMessage(parsed.msg);
    }
  }, [methods]);

  const activeMethod = useMemo(
    () => methods.find((m) => m.id === selectedMethodId) ?? methods[0] ?? null,
    [methods, selectedMethodId]
  );

  const comment = useMemo(
    () =>
      formatDonationComment({
        nickname,
        message,
        maxChars: activeMethod?.max_comment_length ?? 140,
        prefix: page.comment_prefix || DEFAULT_COMMENT_PREFIX,
        maxNickLen: page.max_nick_len || 32,
      }),
    [nickname, message, activeMethod, page.comment_prefix, page.max_nick_len]
  );

  const shareUrl = useMemo(() => {
    const origin =
      typeof window !== "undefined" ? window.location.origin : "https://di.mjkey.ru";
    const hash = buildDonateHash({
      bankId: activeMethod?.id ?? activeMethod?.bank_code,
      nick: nickname,
      msg: message,
    });
    return `${origin}/u/${streamer.slug}${hash}`;
  }, [activeMethod, nickname, message, streamer.slug]);

  useEffect(() => {
    if (!activeMethod) return;
    let cancelled = false;
    generateQrDataUrl(shareUrl)
      .then((url) => {
        if (!cancelled) setQrDataUrl(url);
      })
      .catch(() => {
        if (!cancelled) setQrDataUrl("");
      });
    return () => {
      cancelled = true;
    };
  }, [shareUrl, activeMethod]);

  async function copyText(text: string, kind: "card" | "comment") {
    try {
      await navigator.clipboard.writeText(text);
      if (typeof navigator !== "undefined" && "vibrate" in navigator) {
        navigator.vibrate(25);
      }
      if (kind === "card") {
        setCopiedCard(true);
        setTimeout(() => setCopiedCard(false), 2000);
      } else {
        setCopiedComment(true);
        setTimeout(() => setCopiedComment(false), 2000);
      }
    } catch {
      // Clipboard API requires secure context or user gesture.
    }
  }

  // Re-fetch fresh page data so stale card details are dropped if the streamer goes offline.
  useEffect(() => {
    const timer = window.setInterval(() => {
      router.refresh();
    }, 30000);
    return () => window.clearInterval(timer);
  }, [router]);

  if (data.online === false) {
    return (
      <main className="mx-auto flex w-full max-w-xl flex-1 items-center px-5 py-16 text-center">
        <div className="glass-card w-full rounded-3xl p-8">
          {streamer.avatar_url && (
            <img
              src={streamer.avatar_url}
              alt={streamer.display_name}
              className="mx-auto mb-3 h-16 w-16 rounded-full border-2 shadow-lg"
              style={{ borderColor: accent }}
              referrerPolicy="no-referrer"
            />
          )}
          <h1 className="text-2xl font-bold text-white">{page.title}</h1>
          <div className="mt-1 text-xs text-white/55">@{streamer.twitch_login}</div>
          <p className="mt-4 text-sm text-white/75">
            {mobileMode
              ? "Стример вышел из сети. Номер карты сейчас недоступен."
              : "Стример сейчас не в сети - загляните во время трансляции."}
          </p>
          <div className="mt-6 flex flex-col items-center gap-2.5">
            <button
              type="button"
              onClick={() => window.location.reload()}
              className="btn-brand rounded-xl px-5 py-2.5 text-sm font-semibold"
            >
              Обновить страницу
            </button>
            <Link
              href="/"
              className="rounded-xl border border-white/15 bg-white/5 px-5 py-2 text-sm text-white/75 transition hover:text-white"
            >
              На главную DiDonate
            </Link>
          </div>
        </div>
      </main>
    );
  }

  if (methods.length === 0) {
    return (
      <main className="mx-auto flex w-full max-w-xl flex-1 items-center px-5 py-16 text-center">
        <div className="glass-card w-full rounded-3xl p-8">
          <h1 className="text-2xl font-bold text-white">{page.title}</h1>
          <p className="mt-3 text-sm text-white/65">
            Стример {streamer.display_name} ещё не добавил активные банковские карты.
          </p>
          <Link
            href="/"
            className="mt-6 inline-block rounded-xl border border-white/15 bg-white/5 px-5 py-2.5 text-sm text-white/80 hover:text-white"
          >
            На главную DiDonate
          </Link>
        </div>
      </main>
    );
  }

  if (mobileMode && activeMethod) {
    return (
      <main className="mx-auto min-h-screen w-full max-w-md px-4 py-6">
        <div className="glass-card rounded-3xl p-5 shadow-2xl">
          <div className="mb-5 flex items-center gap-3">
            {streamer.avatar_url && (
              <img
                src={streamer.avatar_url}
                alt={streamer.display_name}
                className="h-12 w-12 rounded-full border-2"
                style={{ borderColor: accent }}
                referrerPolicy="no-referrer"
              />
            )}
            <div>
              <div className="text-xs text-white/55">Прямой перевод для</div>
              <div className="text-lg font-bold text-white">{streamer.display_name}</div>
            </div>
          </div>

          <div className="mb-4 flex items-center justify-between rounded-2xl border border-white/10 bg-[#08060f]/60 px-4 py-3">
            <div className="flex items-center gap-2.5">
              <span
                className="h-3.5 w-3.5 rounded-full"
                style={{ backgroundColor: activeMethod.accent_color }}
              />
              <span className="font-semibold text-white">{activeMethod.bank_name}</span>
            </div>
            <span className="rounded-lg bg-white/10 px-2.5 py-1 text-xs text-white/80">
              {paymentSystemLabel(activeMethod.payment_system)}
            </span>
          </div>

          <div className="mb-4 rounded-2xl border border-white/10 bg-[#08060f]/75 p-4">
            <div className="text-xs text-white/55">Номер карты для перевода</div>
            <div className="mt-1 font-mono text-xl font-bold tracking-wider text-white">
              {activeMethod.formatted_card}
            </div>
            {activeMethod.recipient_name && (
              <div className="mt-1.5 text-xs text-[#6ee7b7]">
                Получатель для проверки: <strong>{activeMethod.recipient_name}</strong>
              </div>
            )}
            <button
              type="button"
              onClick={() => void copyText(activeMethod.card_number, "card")}
              className="mt-3 w-full rounded-xl py-3.5 text-base font-bold text-white shadow-lg transition active:scale-[0.99]"
              style={{ backgroundColor: copiedCard ? "#10b981" : accent }}
            >
              {copiedCard ? "✓ Номер карты скопирован!" : "1. Скопировать номер карты"}
            </button>
          </div>

          <div className="mb-4 rounded-2xl border border-white/10 bg-[#08060f]/75 p-4">
            <div className="text-xs text-white/55">Готовый комментарий к переводу</div>
            <p className="mt-1.5 break-words font-mono text-sm leading-relaxed text-[#6ee7b7]">
              {comment.text}
            </p>
            <button
              type="button"
              onClick={() => void copyText(comment.text, "comment")}
              className="mt-3 w-full rounded-xl bg-emerald-600 py-3.5 text-base font-bold text-white shadow-lg transition hover:bg-emerald-500 active:scale-[0.99]"
            >
              {copiedComment ? "✓ Комментарий скопирован!" : "2. Скопировать комментарий"}
            </button>
          </div>

          <ol className="mb-4 space-y-1 rounded-xl border border-white/10 bg-white/5 p-3 text-xs text-white/65">
            <li>1. Нажмите «Скопировать номер карты» и вставьте в приложении банка.</li>
            <li>2. Вернитесь сюда, скопируйте комментарий и вставьте в поле сообщения.</li>
            <li>3. Отправьте перевод - никаких комиссий сервиса!</li>
          </ol>

          <button
            type="button"
            onClick={() => setMobileMode(false)}
            className="w-full rounded-xl border border-white/15 bg-white/5 py-2.5 text-xs font-medium text-white/80 hover:text-white"
          >
            Изменить банк, ник или сообщение
          </button>
        </div>
      </main>
    );
  }

  return (
    <main className="mx-auto w-full max-w-5xl flex-1 px-5 py-8 sm:py-10">
      <div className="mb-6 flex flex-wrap items-center justify-between gap-3">
        <Link
          href="/"
          className="inline-flex items-center gap-2.5 text-xs font-semibold text-white/75 transition hover:text-white"
        >
          <img src="/logo.png" alt="DiDonate" className="h-7 w-7 rounded-lg" />
          <span>DiDonate · Прямые донаты без комиссий</span>
        </Link>
        <div className="flex items-center gap-2">
          <Link
            href="/faq"
            className="rounded-xl border border-white/10 bg-white/5 px-3 py-1.5 text-xs text-white/70 transition hover:text-white"
          >
            F.A.Q.
          </Link>
          <button
            type="button"
            onClick={() => setMobileMode(true)}
            className="rounded-xl border border-white/15 bg-white/5 px-3 py-1.5 text-xs text-white/80 transition hover:border-[#f43f8e]/50 hover:text-white"
          >
            Мобильный вид
          </button>
        </div>
      </div>

      {/* Streamer Profile Header */}
      <section className="glass-card relative mb-6 overflow-hidden rounded-3xl p-6 shadow-xl">
        <div
          aria-hidden="true"
          className="pointer-events-none absolute -right-12 -top-12 h-44 w-44 rounded-full opacity-25 blur-3xl"
          style={{ backgroundColor: accent }}
        />
        <div className="relative z-10 flex flex-wrap items-center gap-4">
          {streamer.avatar_url && (
            <img
              src={streamer.avatar_url}
              alt={streamer.display_name}
              className="h-16 w-16 rounded-full border-2 shadow-lg"
              style={{ borderColor: accent }}
              referrerPolicy="no-referrer"
            />
          )}
          <div className="min-w-0 flex-1">
            <div className="flex flex-wrap items-center gap-2">
              <h1 className="text-2xl font-bold text-white">{page.title}</h1>
              <span className="rounded-full border border-emerald-400/30 bg-emerald-500/10 px-2.5 py-0.5 text-[11px] font-semibold text-emerald-300">
                0% комиссия
              </span>
            </div>
            <div className="text-xs text-white/55">@{streamer.twitch_login}</div>
            {page.description && (
              <p className="mt-2 whitespace-pre-line text-sm leading-relaxed text-white/80">
                {page.description}
              </p>
            )}
          </div>
        </div>
      </section>

      <div className="grid gap-6 lg:grid-cols-5">
        <section className="glass-card space-y-5 rounded-3xl p-6 lg:col-span-3">
          <div>
            <div className="mb-2.5 text-xs font-semibold uppercase tracking-wider text-white/60">
              1. Выберите банк стримера
            </div>
            <div className="flex flex-wrap gap-2">
              {methods.map((m) => {
                const active = m.id === activeMethod?.id;
                return (
                  <button
                    key={m.id}
                    type="button"
                    onClick={() => setSelectedMethodId(m.id)}
                    className={`flex items-center gap-2 rounded-xl border px-3.5 py-2 text-sm font-medium transition ${
                      active
                        ? "border-[#f43f8e]/70 bg-gradient-to-r from-[#ff9a76]/20 via-[#f43f8e]/20 to-[#8b5cf6]/20 text-white shadow-sm"
                        : "border-white/10 bg-[#08060f]/55 text-white/75 hover:border-white/25 hover:text-white"
                    }`}
                  >
                    <span
                      className="h-2.5 w-2.5 rounded-full"
                      style={{ backgroundColor: m.accent_color }}
                    />
                    <span>{m.bank_name}</span>
                  </button>
                );
              })}
            </div>
          </div>

          <label className="block">
            <span className="mb-1.5 block text-xs text-white/60">Ваш никнейм (необязательно)</span>
            <input
              type="text"
              maxLength={page.max_nick_len || 32}
              value={nickname}
              onChange={(e) => setNickname(e.target.value)}
              placeholder="Аноним"
              className="brand-input w-full rounded-xl px-3.5 py-2.5 text-sm"
            />
          </label>

          <label className="block">
            <span className="mb-1.5 flex items-center justify-between text-xs text-white/60">
              <span>Сообщение стримеру</span>
              <span>Осталось: {comment.remainingForMessage} симв.</span>
            </span>
            <textarea
              rows={3}
              value={message}
              onChange={(e) => setMessage(e.target.value)}
              placeholder="Напишите сообщение для стримера..."
              className="brand-input w-full rounded-xl px-3.5 py-2.5 text-sm"
            />
          </label>

          {activeMethod && (
            <div className="space-y-4 rounded-2xl border border-white/10 bg-gradient-to-br from-[#0d0917]/90 to-[#140e24]/90 p-5">
              <div className="flex flex-wrap items-center justify-between gap-3">
                <div>
                  <div className="text-xs text-white/55">
                    Номер карты ({activeMethod.bank_name} ·{" "}
                    {paymentSystemLabel(activeMethod.payment_system)})
                  </div>
                  <div className="mt-1 font-mono text-xl font-bold tracking-wider text-white sm:text-2xl">
                    {activeMethod.formatted_card}
                  </div>
                  {activeMethod.recipient_name && (
                    <div className="mt-1 text-xs text-[#6ee7b7]">
                      Получатель: <strong>{activeMethod.recipient_name}</strong>
                    </div>
                  )}
                </div>
                <button
                  type="button"
                  onClick={() => void copyText(activeMethod.card_number, "card")}
                  className="rounded-xl px-4 py-2.5 text-xs font-bold text-white shadow-md transition active:scale-[0.98]"
                  style={{ backgroundColor: copiedCard ? "#10b981" : accent }}
                >
                  {copiedCard ? "✓ Карта скопирована" : "Копировать карту"}
                </button>
              </div>

              <div className="border-t border-white/10 pt-3.5">
                <div className="mb-1.5 flex items-center justify-between text-xs text-white/55">
                  <span>Комментарий к переводу</span>
                  <span>
                    {comment.charCount} / {comment.maxChars}
                    {comment.truncated ? " (обрезано)" : ""}
                  </span>
                </div>
                <p className="break-words font-mono text-sm text-[#6ee7b7]">{comment.text}</p>
                <div className="mt-3 flex justify-end">
                  <button
                    type="button"
                    onClick={() => void copyText(comment.text, "comment")}
                    className="rounded-xl bg-emerald-600 px-4 py-2 text-xs font-bold text-white transition hover:bg-emerald-500"
                  >
                    {copiedComment ? "✓ Комментарий скопирован" : "Копировать комментарий"}
                  </button>
                </div>
              </div>
            </div>
          )}

          <div className="rounded-2xl border border-[#ff9a76]/25 bg-[#ff9a76]/10 p-3.5 text-xs leading-relaxed text-[#ffd7c4]">
            Совет: если у вас есть карта того же банка ({activeMethod?.short_name}), переводите с
            неё - внутри одного банка комментарий доходит на 100%. При переводе по номеру карты из
            другого банка многие банки технически не передают текст сообщения.
          </div>
        </section>

        <aside className="glass-card flex flex-col items-center justify-between rounded-3xl p-6 text-center lg:col-span-2">
          <div>
            <h2 className="text-base font-bold text-white">Оплата с телефона по QR</h2>
            <p className="mt-1.5 text-xs leading-relaxed text-white/65">
              Отсканируйте камерой телефона - откроется экран с готовыми кнопками копирования карты
              и комментария. Ник и текст остаются в браузере и не отправляются на сервер.
            </p>
          </div>

          <div className="my-6 rounded-2xl bg-white p-3.5 shadow-xl shadow-[#f43f8e]/15">
            {qrDataUrl ? (
              <img src={qrDataUrl} alt="QR-код для телефона" className="h-56 w-56" />
            ) : (
              <div className="flex h-56 w-56 items-center justify-center text-xs text-slate-500">
                Генерация QR...
              </div>
            )}
          </div>

          <div className="w-full rounded-2xl border border-white/10 bg-[#08060f]/60 p-3.5 text-left text-xs text-white/70">
            <div className="font-semibold text-white">Как это работает на телефоне:</div>
            <div className="mt-1.5 space-y-0.5">
              <div>1. Наведите камеру на QR-код</div>
              <div>2. В одно нажатие скопируйте номер карты</div>
              <div>3. Скопируйте комментарий и вставьте в банке</div>
            </div>
          </div>
        </aside>
      </div>
    </main>
  );
}
