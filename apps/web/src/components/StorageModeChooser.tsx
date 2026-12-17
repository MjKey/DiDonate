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
    summary: "Карты сохраняются в базе сайта — удобно для 24/7 приёма донатов.",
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
    return <div className="py-16 text-center text-sm text-white/60">Загрузка...</div>;
  }

  if (unauthorized) {
    return (
      <div className="glass-card rounded-3xl p-8 text-center">
        <h1 className="text-xl font-bold text-white">Нужно войти через Twitch</h1>
        <p className="mt-2 text-sm text-white/65">
          Авторизуйтесь, чтобы выбрать, как хранить карты.
        </p>
        <a
          href="/api/v1/auth/twitch"
          className="btn-brand mt-5 inline-block rounded-xl px-6 py-3 text-sm font-semibold"
        >
          Войти через Twitch
        </a>
      </div>
    );
  }

  if (state?.card_storage_mode) {
    const currentLabel =
      OPTIONS.find((o) => o.id === state.card_storage_mode)?.title ?? state.card_storage_mode;
    return (
      <div className="glass-card rounded-3xl p-8 text-center">
        <h1 className="text-xl font-bold text-white">Режим хранения карт уже выбран</h1>
        <p className="mt-2 text-sm text-white/75">
          Текущий режим: <strong>{currentLabel}</strong>. Изменить его всегда можно во вкладке
          «Доступ и хранение» личного кабинета.
        </p>
        <Link
          href="/dashboard"
          className="btn-brand mt-5 inline-block rounded-xl px-6 py-3 text-sm font-semibold"
        >
          Перейти в личный кабинет
        </Link>
      </div>
    );
  }

  return (
    <div className="glass-card rounded-3xl p-6 sm:p-8">
      <div className="mb-6">
        <div className="text-xs font-semibold uppercase tracking-wider text-[#ffbfa3]">
          Настройка аккаунта
        </div>
        <h1 className="mt-1.5 text-2xl font-bold text-white sm:text-3xl">
          Где хранить номера банковских карт?
        </h1>
        <p className="mt-2 text-sm leading-relaxed text-white/70">
          Выберите удобный вариант. Пока режим не выбран, ваша публичная страница доната скрыта.
          Вы сможете поменять выбор в любой момент в личном кабинете.
        </p>
      </div>

      {error && (
        <div className="mb-4 rounded-2xl border border-rose-500/40 bg-rose-500/15 p-3.5 text-sm text-rose-200">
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
              className={`rounded-2xl border p-5 text-left transition ${
                active
                  ? "border-[#f43f8e] bg-gradient-to-br from-[#ff9a76]/15 via-[#f43f8e]/15 to-[#8b5cf6]/15 shadow-lg shadow-[#f43f8e]/15"
                  : "border-white/10 bg-[#08060f]/55 hover:border-white/25"
              }`}
            >
              <div className="flex items-center justify-between gap-2">
                <span className="text-base font-bold text-white">{option.title}</span>
                <span
                  className={`flex h-5 w-5 items-center justify-center rounded-full border text-xs ${
                    active
                      ? "border-[#ff9a76] bg-gradient-to-r from-[#ff9a76] to-[#f43f8e] text-white"
                      : "border-white/25 text-transparent"
                  }`}
                >
                  ✓
                </span>
              </div>
              <p className="mt-1.5 text-sm text-white/80">{option.summary}</p>
              <ul className="mt-3 space-y-1.5 text-xs leading-relaxed text-white/65">
                {option.points.map((point) => (
                  <li key={point}>• {point}</li>
                ))}
              </ul>
            </button>
          );
        })}
      </div>

      <div className="mt-6 flex flex-wrap items-center justify-between gap-3 border-t border-white/10 pt-5">
        <div className="flex items-center gap-4 text-sm">
          <Link href="/" className="text-white/60 transition hover:text-white">
            ← На главную
          </Link>
          <Link href="/faq" className="text-[#ffbfa3] transition hover:text-white">
            Подробнее в F.A.Q.
          </Link>
        </div>
        <button
          type="button"
          onClick={() => void handleConfirm()}
          disabled={!selected || busy}
          className="btn-brand rounded-xl px-6 py-2.5 text-sm font-semibold disabled:cursor-not-allowed disabled:opacity-50"
        >
          {busy ? "Сохранение..." : "Подтвердить выбор"}
        </button>
      </div>
    </div>
  );
}
