"use client";

import Link from "next/link";
import { useEffect, useState } from "react";
import { CardStorageMode } from "@/lib/types";

interface StorageModeState {
  card_storage_mode: CardStorageMode | null;
  payment_methods_count: number;
  can_switch_to_app_only: boolean;
}

const OPTIONS: {
  id: CardStorageMode;
  title: string;
  summary: string;
  points: string[];
}[] = [
  {
    id: "server",
    title: "На сервере",
    summary: "Карты сохраняются в базе сайта - удобно для круглосуточного приёма донатов.",
    points: [
      "Зрители могут донатить в любой момент, даже когда приложение выключено.",
      "Карты удобно добавлять и редактировать прямо в личном кабинете на сайте.",
      "Срок действия и CVV-код никогда не запрашиваются и не сохраняются.",
    ],
  },
  {
    id: "app_only",
    title: "Только через приложение",
    summary: "Номера карт хранятся локально на вашем ПК и не лежат в базе сайта.",
    points: [
      "Карты находятся у вас на компьютере и публикуются, пока приложение запущено.",
      "Редактировать и включать карты можно прямо в десктопном клиенте DiDonate.",
      "Когда приложение закрыто, страница показывает «Стример сейчас не в сети».",
    ],
  },
];

export function StorageModeChooser() {
  const [state, setState] = useState<StorageModeState | null>(null);
  const [loading, setLoading] = useState(true);
  const [unauthorized, setUnauthorized] = useState(false);
  const [selected, setSelected] = useState<CardStorageMode | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    (async () => {
      try {
        const res = await fetch("/api/v1/me/storage-mode", { credentials: "include" });
        if (res.status === 401) {
          if (!cancelled) setUnauthorized(true);
          return;
        }
        if (!res.ok) throw new Error("bad status");
        const data = (await res.json()) as StorageModeState;
        if (!cancelled) setState(data);
      } catch {
        if (!cancelled) setError("Не удалось загрузить текущий режим хранения карт");
      } finally {
        if (!cancelled) setLoading(false);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, []);

  async function handleConfirm() {
    if (!selected) return;
    setBusy(true);
    setError(null);
    try {
      const res = await fetch("/api/v1/me/storage-mode", {
        method: "PUT",
        credentials: "include",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ mode: selected }),
      });
      const json = (await res.json()) as { error?: string };
      if (!res.ok) {
        setError(json.error ?? "Не удалось сохранить режим хранения карт");
        return;
      }
      window.location.href = "/dashboard";
    } catch {
      setError("Не удалось связаться с сервером. Попробуйте ещё раз.");
    } finally {
      setBusy(false);
    }
  }

  if (loading) {
    return <div className="py-16 text-center text-sm text-[var(--ink-muted)]">Загрузка...</div>;
  }

  if (unauthorized) {
    return (
      <div className="surface p-5 text-center sm:p-8">
        <h1 className="font-display text-xl font-bold text-[var(--ink-primary)]">
          Нужно войти через Twitch
        </h1>
        <p className="mt-2 text-sm text-[var(--ink-secondary)]">
          Авторизуйтесь, чтобы выбрать, как хранить карты.
        </p>
        <a href="/api/v1/auth/twitch" className="btn-primary mt-5 px-6 py-3 text-sm">
          Войти через Twitch
        </a>
      </div>
    );
  }

  if (state?.card_storage_mode) {
    const currentLabel =
      OPTIONS.find((o) => o.id === state.card_storage_mode)?.title ?? state.card_storage_mode;
    return (
      <div className="surface p-5 text-center sm:p-8">
        <h1 className="font-display text-xl font-bold text-[var(--ink-primary)]">
          Режим хранения карт уже выбран
        </h1>
        <p className="mt-2 text-sm text-[var(--ink-secondary)]">
          Текущий режим: <strong className="text-[var(--ink-primary)]">{currentLabel}</strong>.
          Изменить его всегда можно во вкладке «Доступ и хранение» личного кабинета.
        </p>
        <Link href="/dashboard" className="btn-primary mt-5 px-6 py-3 text-sm">
          Перейти в личный кабинет
        </Link>
      </div>
    );
  }

  return (
    <div className="surface p-5 sm:p-8">
      <div className="mb-6">
        <h1 className="font-display text-xl font-bold text-[var(--ink-primary)] sm:text-3xl">
          Где хранить номера банковских карт?
        </h1>
        <p className="mt-2 text-sm leading-relaxed text-[var(--ink-secondary)]">
          Выберите удобный вариант. Пока режим не выбран, ваша публичная страница доната скрыта.
          Вы сможете поменять выбор в любой момент в личном кабинете.
        </p>
      </div>

      {error && (
        <div className="mb-4 rounded-xl border border-[var(--danger)] bg-[var(--danger-soft)] p-3.5 text-sm text-[var(--ink-primary)]">
          {error}
        </div>
      )}

      <div className="grid gap-4 md:grid-cols-2">
        {OPTIONS.map((option) => {
          const active = selected === option.id;
          return (
            <button
              key={option.id}
              type="button"
              aria-pressed={active}
              onClick={() => setSelected(option.id)}
              className={`rounded-xl border p-4 text-left transition-colors sm:p-5 ${
                active
                  ? "border-[var(--accent)] bg-[var(--accent-soft)]"
                  : "border-[var(--border-subtle)] bg-[var(--bg-surface-2)] hover:border-[var(--border-strong)]"
              }`}
            >
              <div className="flex items-center justify-between gap-2">
                <span className="font-display text-base font-bold text-[var(--ink-primary)]">
                  {option.title}
                </span>
                <span
                  className={`flex h-5 w-5 items-center justify-center rounded-full border text-xs ${
                    active
                      ? "border-[var(--accent)] bg-[var(--accent)] text-[var(--accent-ink)]"
                      : "border-[var(--border-strong)] text-transparent"
                  }`}
                >
                  ✓
                </span>
              </div>
              <p className="mt-1.5 text-sm text-[var(--ink-secondary)]">{option.summary}</p>
              <ul className="mt-3 space-y-1.5 text-xs leading-relaxed text-[var(--ink-muted)]">
                {option.points.map((point) => (
                  <li key={point}>• {point}</li>
                ))}
              </ul>
            </button>
          );
        })}
      </div>

      <div className="mt-6 flex flex-col gap-4 border-t border-[var(--border-subtle)] pt-5 sm:flex-row sm:flex-wrap sm:items-center sm:justify-between">
        <div className="flex flex-wrap items-center gap-5 text-sm">
          <Link
            href="/"
            className="text-[var(--ink-secondary)] transition-colors hover:text-[var(--ink-primary)]"
          >
            На главную
          </Link>
          <Link
            href="/faq"
            className="text-[var(--accent)] transition-colors hover:text-[var(--accent-hover)]"
          >
            Подробнее в F.A.Q.
          </Link>
        </div>
        <button
          type="button"
          onClick={() => void handleConfirm()}
          disabled={!selected || busy}
          className="btn-primary w-full px-6 py-2.5 text-sm sm:w-auto"
        >
          {busy ? "Сохранение..." : "Подтвердить выбор"}
        </button>
      </div>
    </div>
  );
}
