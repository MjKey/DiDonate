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
    summary: "Сервер хранит номера ваших карт в базе данных.",
    points: [
      "Донатить можно в любой момент — даже когда приложение выключено.",
      "Карты добавляются и редактируются прямо на сайте.",
      "При утечке базы данных или резервных копий номера карт окажутся в них.",
    ],
  },
  {
    id: "app_only",
    title: "Только через приложение",
    summary: "Сервер не хранит номера карт — только оформление страницы.",
    points: [
      "Номеров карт нет в базе данных сервера и в резервных копиях.",
      "Реквизиты хранятся на вашем ПК и передаются в оперативную память сервера, пока приложение запущено.",
      "Пока приложение выключено, страница показывает «Стример сейчас не в сети».",
      "Нужно установленное приложение DiDonate.",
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
    return <div className="py-16 text-center text-sm text-slate-400">Загрузка...</div>;
  }

  if (unauthorized) {
    return (
      <div className="rounded-3xl border border-slate-800 bg-slate-900/80 p-8 text-center">
        <h1 className="text-xl font-bold text-white">Нужно войти через Twitch</h1>
        <p className="mt-2 text-sm text-slate-400">
          Авторизуйтесь, чтобы выбрать, как хранить карты.
        </p>
        <a
          href="/api/v1/auth/twitch"
          className="mt-5 inline-block rounded-xl bg-violet-600 px-5 py-3 text-sm font-semibold text-white hover:bg-violet-500"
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
      <div className="rounded-3xl border border-slate-800 bg-slate-900/80 p-8 text-center">
        <h1 className="text-xl font-bold text-white">Режим хранения карт уже выбран</h1>
        <p className="mt-2 text-sm text-slate-300">
          Текущий режим: <strong>{currentLabel}</strong>. Изменить его можно во вкладке
          «Безопасность и аудит» личного кабинета.
        </p>
        <Link
          href="/dashboard"
          className="mt-5 inline-block rounded-xl bg-violet-600 px-5 py-3 text-sm font-semibold text-white hover:bg-violet-500"
        >
          Перейти в личный кабинет
        </Link>
      </div>
    );
  }

  return (
    <div>
      <div className="mb-6">
        <div className="text-xs font-semibold uppercase tracking-wide text-violet-300">
          Шаг после регистрации
        </div>
        <h1 className="mt-1 text-2xl font-bold text-white">
          Где хранить номера банковских карт?
        </h1>
        <p className="mt-2 text-sm leading-relaxed text-slate-400">
          Выберите один из режимов. Пока выбор не сделан, ваша страница доната не публикуется.
          Режим можно изменить позже в личном кабинете.
        </p>
      </div>

      {error && (
        <div className="mb-4 rounded-xl border border-rose-500/40 bg-rose-500/10 p-3 text-sm text-rose-200">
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
                  ? "border-violet-400 bg-violet-600/15 shadow-lg shadow-violet-950/40"
                  : "border-slate-800 bg-slate-900/70 hover:border-slate-600"
              }`}
            >
              <div className="flex items-center justify-between gap-2">
                <span className="text-base font-semibold text-white">{option.title}</span>
                <span
                  className={`flex h-5 w-5 items-center justify-center rounded-full border text-xs ${
                    active
                      ? "border-violet-300 bg-violet-500 text-white"
                      : "border-slate-600 text-transparent"
                  }`}
                >
                  ✓
                </span>
              </div>
              <p className="mt-1.5 text-sm text-slate-300">{option.summary}</p>
              <ul className="mt-3 space-y-1.5 text-xs leading-relaxed text-slate-400">
                {option.points.map((point) => (
                  <li key={point}>• {point}</li>
                ))}
              </ul>
            </button>
          );
        })}
      </div>

      <div className="mt-5 rounded-xl border border-amber-500/25 bg-amber-500/5 p-3.5 text-xs leading-relaxed text-amber-200/90">
        Честно о режиме «Только через приложение»: он защищает от утечки базы данных и резервных
        копий сервера, но не от полной компрометации работающего сервера API — пока приложение
        запущено, реквизиты находятся в оперативной памяти сервера.
      </div>

      <div className="mt-6 flex flex-wrap items-center justify-between gap-3">
        <Link href="/" className="text-sm text-slate-400 hover:text-slate-200">
          ← На главную
        </Link>
        <button
          type="button"
          onClick={() => void handleConfirm()}
          disabled={!selected || busy}
          className="rounded-xl bg-violet-600 px-6 py-2.5 text-sm font-semibold text-white transition hover:bg-violet-500 disabled:cursor-not-allowed disabled:opacity-50"
        >
          {busy ? "Сохранение..." : "Подтвердить выбор"}
        </button>
      </div>
    </div>
  );
}
