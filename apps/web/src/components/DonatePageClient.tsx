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
  const accent = page.theme_json?.accent || "#F47153";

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
        <div className="surface w-full p-8">
          {streamer.avatar_url && (
            <img
              src={streamer.avatar_url}
              alt={streamer.display_name}
              className="mx-auto mb-3 h-16 w-16 rounded-full border-2"
              style={{ borderColor: accent }}
              referrerPolicy="no-referrer"
            />
          )}
          <h1 className="font-display text-2xl font-bold text-[var(--ink-primary)]">{page.title}</h1>
          <div className="mt-1 text-xs text-[var(--ink-muted)]">@{streamer.twitch_login}</div>
          <p className="mt-4 text-sm text-[var(--ink-secondary)]">
            {mobileMode
              ? "Стример вышел из сети. Номер карты сейчас недоступен."
              : "Стример сейчас не в сети - загляните во время трансляции."}
          </p>
          <div className="mt-6 flex flex-col items-center gap-2.5">
            <button
              type="button"
              onClick={() => window.location.reload()}
              className="btn-primary px-5 py-2.5 text-sm"
            >
              Обновить страницу
            </button>
            <Link href="/" className="btn-secondary px-5 py-2 text-sm">
              На главную DiDonate
            </Link>
          </div>
        </div>
      </main>
    );
  }

  if (methods.length === 0) {
    return (
      <main className="mx-auto flex w-full max-w-xl flex-1 items-center px-4 py-12 text-center sm:px-5 sm:py-16">
        <div className="surface w-full p-5 sm:p-8">
          <h1 className="font-display text-2xl font-bold text-[var(--ink-primary)]">{page.title}</h1>
          <p className="mt-3 text-sm text-[var(--ink-secondary)]">
            Стример {streamer.display_name} ещё не добавил активные банковские карты.
          </p>
          <Link href="/" className="btn-secondary mt-6 px-5 py-2.5 text-sm">
            На главную DiDonate
          </Link>
        </div>
      </main>
    );
  }

  if (mobileMode && activeMethod) {
    return (
      <main className="mx-auto min-h-screen w-full max-w-md px-4 py-6">
        <div className="surface p-5">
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
              <div className="text-xs text-[var(--ink-muted)]">Прямой перевод для</div>
              <div className="font-display text-lg font-bold text-[var(--ink-primary)]">
                {streamer.display_name}
              </div>
            </div>
          </div>

          <div className="surface-well mb-4 flex items-center justify-between px-4 py-3">
            <div className="flex items-center gap-2.5">
              <span
                className="h-3 w-3 rounded-full"
                style={{ backgroundColor: activeMethod.accent_color }}
              />
              <span className="font-semibold text-[var(--ink-primary)]">
                {activeMethod.bank_name}
              </span>
            </div>
            <span className="rounded-md border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 py-0.5 text-xs text-[var(--ink-secondary)]">
              {paymentSystemLabel(activeMethod.payment_system)}
            </span>
          </div>

          <div className="surface-well mb-4 p-4">
            <div className="text-xs text-[var(--ink-muted)]">Номер карты для перевода</div>
            <div className="tabular-mono mt-1 break-all text-lg font-bold tracking-wider text-[var(--ink-primary)] sm:text-xl">
              {activeMethod.formatted_card}
            </div>
            {activeMethod.recipient_name && (
              <div className="mt-1.5 text-xs text-[var(--ok)]">
                Получатель для проверки: <strong>{activeMethod.recipient_name}</strong>
              </div>
            )}
            <button
              type="button"
              onClick={() => void copyText(activeMethod.card_number, "card")}
              className="mt-3 w-full rounded-xl py-3.5 text-sm font-bold text-[var(--accent-ink)] transition-opacity hover:opacity-95"
              style={{ backgroundColor: copiedCard ? "var(--ok)" : accent }}
            >
              {copiedCard ? "Номер карты скопирован" : "1. Скопировать номер карты"}
            </button>
          </div>

          <div className="surface-well mb-4 p-4">
            <div className="text-xs text-[var(--ink-muted)]">Готовый комментарий к переводу</div>
            <p className="tabular-mono mt-1.5 break-words text-sm leading-relaxed text-[var(--ok)]">
              {comment.text}
            </p>
            <button
              type="button"
              onClick={() => void copyText(comment.text, "comment")}
              className="mt-3 w-full rounded-xl bg-[var(--ok)] py-3.5 text-sm font-bold text-[var(--accent-ink)] transition-opacity hover:opacity-95"
            >
              {copiedComment ? "Комментарий скопирован" : "2. Скопировать комментарий"}
            </button>
          </div>

          <ol className="mb-4 space-y-1 border-t border-[var(--border-subtle)] pt-3 text-xs text-[var(--ink-secondary)]">
            <li>1. Скопируйте номер карты и вставьте в приложении банка.</li>
            <li>2. Вернитесь сюда, скопируйте комментарий и вставьте в поле сообщения.</li>
            <li>3. Отправьте перевод - сервис не берёт комиссию.</li>
          </ol>

          <button
            type="button"
            onClick={() => setMobileMode(false)}
            className="btn-secondary w-full py-2.5 text-xs"
          >
            Изменить банк, ник или сообщение
          </button>
        </div>
      </main>
    );
  }

  return (
    <main className="mx-auto w-full max-w-5xl flex-1 px-4 py-6 sm:px-5 sm:py-10">
      <div className="mb-5 flex flex-wrap items-center justify-between gap-2.5 sm:mb-6 sm:gap-3">
        <Link
          href="/"
          className="inline-flex items-center gap-2.5 rounded-full border border-[var(--border-strong)] bg-[var(--bg-surface)] py-1 pl-1 pr-3.5 transition-colors hover:border-[var(--accent)] sm:gap-3 sm:py-1.5 sm:pl-1.5 sm:pr-4"
        >
          <span className="flex h-9 w-9 items-center justify-center rounded-full border border-[var(--border-subtle)] bg-[var(--bg-canvas)] sm:h-10 sm:w-10">
            <img src="/logo.png" alt="DiDonate" className="h-6 w-6 rounded-full sm:h-7 sm:w-7" />
          </span>
          <span className="font-display text-sm font-semibold text-[var(--ink-primary)]">
            DiDonate
          </span>
        </Link>
        <div className="flex items-center gap-2">
          <Link href="/faq" className="btn-secondary rounded-full px-3.5 py-2 text-xs sm:px-4">
            F.A.Q.
          </Link>
          <button
            type="button"
            onClick={() => setMobileMode(true)}
            className="btn-secondary rounded-full px-3.5 py-2 text-xs sm:px-4"
          >
            Мобильный вид
          </button>
        </div>
      </div>

      {/* Streamer Profile Header */}
      <section className="surface mb-6 flex flex-wrap items-start gap-3.5 p-4 sm:items-center sm:gap-4 sm:p-6">
        {streamer.avatar_url && (
          <img
            src={streamer.avatar_url}
            alt={streamer.display_name}
            className="h-14 w-14 shrink-0 rounded-full border-2 sm:h-16 sm:w-16"
            style={{ borderColor: accent }}
            referrerPolicy="no-referrer"
          />
        )}
        <div className="min-w-0 flex-1">
          <div className="flex flex-wrap items-center gap-2 sm:gap-3">
            <h1 className="font-display text-xl font-bold text-[var(--ink-primary)] sm:text-2xl">
              {page.title}
            </h1>
            <span className="rounded-md border border-[var(--border-subtle)] bg-[var(--bg-surface-2)] px-2.5 py-0.5 text-xs font-medium text-[var(--ok)]">
              0% комиссия
            </span>
          </div>
          <div className="text-xs text-[var(--ink-muted)]">@{streamer.twitch_login}</div>
          {page.description && (
            <p className="mt-2 whitespace-pre-line text-sm leading-relaxed text-[var(--ink-secondary)]">
              {page.description}
            </p>
          )}
        </div>
      </section>

      <div className="grid gap-6 lg:grid-cols-5">
        <section className="surface space-y-5 p-4 sm:p-6 lg:col-span-3">
          <div>
            <div className="mb-2.5 text-xs font-semibold text-[var(--ink-secondary)]">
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
                    className={`flex items-center gap-2 rounded-lg border px-3 py-2 text-xs font-medium transition-colors sm:px-3.5 sm:text-sm ${
                      active
                        ? "border-[var(--accent)] bg-[var(--accent-soft)] text-[var(--ink-primary)]"
                        : "border-[var(--border-subtle)] bg-[var(--bg-surface-2)] text-[var(--ink-secondary)] hover:border-[var(--border-strong)] hover:text-[var(--ink-primary)]"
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

          <label className="block min-w-0">
            <span className="mb-1.5 block text-xs text-[var(--ink-muted)]">
              Ваш никнейм (необязательно)
            </span>
            <input
              type="text"
              maxLength={page.max_nick_len || 32}
              value={nickname}
              onChange={(e) => setNickname(e.target.value)}
              placeholder="Аноним"
              className="field w-full px-3.5 py-2.5 text-base sm:text-sm"
            />
          </label>

          <label className="block min-w-0">
            <span className="mb-1.5 flex items-center justify-between text-xs text-[var(--ink-muted)]">
              <span>Сообщение стримеру</span>
              <span>Осталось: {comment.remainingForMessage} симв.</span>
            </span>
            <textarea
              rows={3}
              value={message}
              onChange={(e) => setMessage(e.target.value)}
              placeholder="Напишите сообщение для стримера..."
              className="field w-full px-3.5 py-2.5 text-base sm:text-sm"
            />
          </label>

          {activeMethod && (
            <div className="surface-well space-y-4 p-4 sm:p-5">
              <div className="flex flex-col gap-3 sm:flex-row sm:flex-wrap sm:items-center sm:justify-between">
                <div className="min-w-0">
                  <div className="text-xs text-[var(--ink-muted)]">
                    Номер карты ({activeMethod.bank_name} /{" "}
                    {paymentSystemLabel(activeMethod.payment_system)})
                  </div>
                  <div className="tabular-mono mt-1 break-all text-lg font-bold tracking-wider text-[var(--ink-primary)] sm:text-2xl">
                    {activeMethod.formatted_card}
                  </div>
                  {activeMethod.recipient_name && (
                    <div className="mt-1 text-xs text-[var(--ok)]">
                      Получатель: <strong>{activeMethod.recipient_name}</strong>
                    </div>
                  )}
                </div>
                <button
                  type="button"
                  onClick={() => void copyText(activeMethod.card_number, "card")}
                  className="w-full rounded-xl px-4 py-2.5 text-xs font-bold text-[var(--accent-ink)] transition-opacity hover:opacity-95 sm:w-auto"
                  style={{ backgroundColor: copiedCard ? "var(--ok)" : accent }}
                >
                  {copiedCard ? "Карта скопирована" : "Копировать карту"}
                </button>
              </div>

              <div className="border-t border-[var(--border-subtle)] pt-3.5">
                <div className="mb-1.5 flex items-center justify-between text-xs text-[var(--ink-muted)]">
                  <span>Комментарий к переводу</span>
                  <span className="tabular-mono">
                    {comment.charCount} / {comment.maxChars}
                    {comment.truncated ? " (обрезано)" : ""}
                  </span>
                </div>
                <p className="tabular-mono break-words text-sm text-[var(--ok)]">{comment.text}</p>
                <div className="mt-3 flex justify-end">
                  <button
                    type="button"
                    onClick={() => void copyText(comment.text, "comment")}
                    className="w-full rounded-xl bg-[var(--ok)] px-4 py-2.5 text-xs font-bold text-[var(--accent-ink)] transition-opacity hover:opacity-95 sm:w-auto sm:py-2"
                  >
                    {copiedComment ? "Комментарий скопирован" : "Копировать комментарий"}
                  </button>
                </div>
              </div>
            </div>
          )}

          <p className="border-t border-[var(--border-subtle)] pt-3 text-xs leading-relaxed text-[var(--ink-secondary)]">
            Совет: если у вас есть карта того же банка ({activeMethod?.short_name}), переводите с
            неё - внутри одного банка комментарий доходит всегда. При межбанковском переводе по
            номеру карты многие банки не передают текст сообщения.
          </p>
        </section>

        <aside className="surface flex flex-col items-center justify-between p-4 text-center sm:p-6 lg:col-span-2">
          <div>
            <h2 className="font-display text-base font-bold text-[var(--ink-primary)]">
              Оплата с телефона по QR
            </h2>
            <p className="mt-1.5 text-xs leading-relaxed text-[var(--ink-secondary)]">
              Отсканируйте камерой телефона - откроется экран с готовыми кнопками копирования карты
              и комментария. Ник и текст остаются в браузере и не отправляются на сервер.
            </p>
          </div>

          <div className="my-5 rounded-2xl border border-[var(--border-subtle)] bg-white p-3 sm:my-6">
            {qrDataUrl ? (
              <img src={qrDataUrl} alt="QR-код для телефона" className="h-48 w-48 sm:h-56 sm:w-56" />
            ) : (
              <div className="flex h-48 w-48 items-center justify-center text-xs text-slate-500 sm:h-56 sm:w-56">
                Генерация QR...
              </div>
            )}
          </div>

          <div className="w-full border-t border-[var(--border-subtle)] pt-3.5 text-left text-xs text-[var(--ink-secondary)]">
            <div className="font-semibold text-[var(--ink-primary)]">
              Как это работает на телефоне:
            </div>
            <div className="mt-1.5 space-y-1">
              <div>1. Наведите камеру на QR-код</div>
              <div>2. Скопируйте номер карты в одно касание</div>
              <div>3. Скопируйте комментарий и вставьте в банке</div>
            </div>
          </div>
        </aside>
      </div>
    </main>
  );
}
