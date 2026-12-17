"use client";

import Link from "next/link";
import { useCallback, useEffect, useMemo, useState } from "react";
import {
  BankOption,
  DEFAULT_COMMENT_PREFIX,
  FALLBACK_BANKS,
  paymentSystemLabel,
  validateCardClient,
} from "@/lib/comment";
import {
  AuditLogEntry,
  CabinetPaymentMethod,
  CardStorageMode,
  MeResponse,
} from "@/lib/types";

type DashTab = "cards" | "page" | "desktop" | "security";

interface StorageModeState {
  card_storage_mode: CardStorageMode | null;
  payment_methods_count: number;
  can_switch_to_app_only: boolean;
  app_online: boolean;
}

const THEME_PRESETS = [
  { id: "midnight", label: "Midnight" },
  { id: "cyber", label: "Cyberpunk" },
  { id: "emerald", label: "Emerald" },
  { id: "crimson", label: "Crimson" },
];

export function DashboardClient() {
  const [me, setMe] = useState<MeResponse | null>(null);
  const [banks, setBanks] = useState<BankOption[]>(FALLBACK_BANKS);
  const [auditLogs, setAuditLogs] = useState<AuditLogEntry[]>([]);
  const [loading, setLoading] = useState(true);
  const [authError, setAuthError] = useState<string | null>(null);
  const [tab, setTab] = useState<DashTab>("cards");
  const [notice, setNotice] = useState<{ type: "ok" | "err"; text: string } | null>(null);
  const [storageModeState, setStorageModeState] = useState<StorageModeState | null>(null);
  const [storageModeBusy, setStorageModeBusy] = useState(false);

  // New card form state
  const [newBankCode, setNewBankCode] = useState("tbank");
  const [newCustomBankName, setNewCustomBankName] = useState("");
  const [newCardNumber, setNewCardNumber] = useState("");
  const [newRecipient, setNewRecipient] = useState("");
  const [cardBusy, setCardBusy] = useState(false);

  // Page settings state
  const [slug, setSlug] = useState("");
  const [title, setTitle] = useState("");
  const [description, setDescription] = useState("");
  const [commentPrefix, setCommentPrefix] = useState(DEFAULT_COMMENT_PREFIX);
  const [themePreset, setThemePreset] = useState("midnight");
  const [themeAccent, setThemeAccent] = useState("#7C5CFF");
  const [maxNickLen, setMaxNickLen] = useState(32);
  const [maxMsgLen, setMaxMsgLen] = useState(150);
  const [isPublished, setIsPublished] = useState(true);
  const [pageBusy, setPageBusy] = useState(false);
  const [copiedLink, setCopiedLink] = useState(false);
  const [accountBusy, setAccountBusy] = useState(false);

  const syncPageFields = useCallback((data: MeResponse) => {
    setSlug(data.user.slug);
    setTitle(data.page.title);
    setDescription(data.page.description);
    setCommentPrefix(data.page.comment_prefix || DEFAULT_COMMENT_PREFIX);
    setThemePreset(data.page.theme_json?.preset ?? "midnight");
    setThemeAccent(data.page.theme_json?.accent ?? "#7C5CFF");
    setMaxNickLen(data.page.max_nick_len);
    setMaxMsgLen(data.page.max_msg_len);
    setIsPublished(data.page.is_published);
  }, []);

  const loadAll = useCallback(async () => {
    setLoading(true);
    try {
      const [banksRes, meRes] = await Promise.all([
        fetch("/api/v1/banks"),
        fetch("/api/v1/me", { credentials: "include" }),
      ]);
      if (banksRes.ok) {
        const bJson = (await banksRes.json()) as { banks?: BankOption[] };
        if (bJson.banks?.length) setBanks(bJson.banks);
      }
      if (meRes.ok) {
        const data = (await meRes.json()) as MeResponse;
        setMe(data);
        syncPageFields(data);
        const auditRes = await fetch("/api/v1/me/audit", { credentials: "include" });
        if (auditRes.ok) {
          setAuditLogs((await auditRes.json()) as AuditLogEntry[]);
        }
        const modeRes = await fetch("/api/v1/me/storage-mode", { credentials: "include" });
        if (modeRes.ok) {
          setStorageModeState((await modeRes.json()) as StorageModeState);
        }
      } else {
        setMe(null);
      }
    } catch {
      setNotice({ type: "err", text: "Не удалось загрузить данные кабинета" });
    } finally {
      setLoading(false);
    }
  }, [syncPageFields]);

  const refreshStorageMode = useCallback(async () => {
    const res = await fetch("/api/v1/me/storage-mode", { credentials: "include" });
    if (res.ok) {
      setStorageModeState((await res.json()) as StorageModeState);
    }
  }, []);

  useEffect(() => {
    const params = new URLSearchParams(window.location.search);
    const errParam = params.get("auth_error");
    if (errParam) {
      setAuthError(errParam);
    }
    void loadAll();
  }, [loadAll]);

  useEffect(() => {
    if (tab === "security" && me) {
      void refreshStorageMode();
    }
  }, [tab, me, refreshStorageMode]);

  const cardValidation = useMemo(() => validateCardClient(newCardNumber), [newCardNumber]);

  const publicUrl = useMemo(() => {
    if (!me) return "";
    if (typeof window !== "undefined") {
      return `${window.location.origin}/u/${me.user.slug}`;
    }
    return `https://di.mjkey.ru/u/${me.user.slug}`;
  }, [me]);

  async function handleAddCard(e: React.FormEvent) {
    e.preventDefault();
    if (!cardValidation.valid) {
      setNotice({ type: "err", text: cardValidation.error ?? "Введите корректный номер карты" });
      return;
    }
    setCardBusy(true);
    setNotice(null);
    try {
      const res = await fetch("/api/v1/me/payment-methods", {
        method: "POST",
        credentials: "include",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          bank_code: newBankCode,
          custom_bank_name: newBankCode === "custom" ? newCustomBankName : null,
          card_number: cardValidation.normalized,
          recipient_name: newRecipient || null,
          is_enabled: true,
        }),
      });
      const json = (await res.json()) as { error?: string };
      if (!res.ok) {
        setNotice({ type: "err", text: json.error ?? "Ошибка добавления карты" });
        return;
      }
      setNewCardNumber("");
      setNewCustomBankName("");
      setNewRecipient("");
      setNotice({ type: "ok", text: "Банковская карта добавлена" });
      await loadAll();
    } finally {
      setCardBusy(false);
    }
  }

  async function handleToggleCard(card: CabinetPaymentMethod) {
    const res = await fetch(`/api/v1/me/payment-methods/${card.id}`, {
      method: "PATCH",
      credentials: "include",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ is_enabled: !card.is_enabled }),
    });
    if (res.ok) {
      await loadAll();
    }
  }

  async function handleDeleteCard(card: CabinetPaymentMethod) {
    const res = await fetch(`/api/v1/me/payment-methods/${card.id}`, {
      method: "DELETE",
      credentials: "include",
    });
    if (res.ok) {
      setNotice({ type: "ok", text: `Карта ${card.masked_card} удалена` });
      await loadAll();
    }
  }

  async function handleMoveCard(index: number, delta: -1 | 1) {
    if (!me) return;
    const list = [...me.payment_methods];
    const target = index + delta;
    if (target < 0 || target >= list.length) return;
    const [item] = list.splice(index, 1);
    list.splice(target, 0, item);
    const res = await fetch("/api/v1/me/payment-methods/reorder", {
      method: "PUT",
      credentials: "include",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ ids: list.map((c) => c.id) }),
    });
    if (res.ok) {
      await loadAll();
    }
  }

  async function handleSavePage(e: React.FormEvent) {
    e.preventDefault();
    setPageBusy(true);
    setNotice(null);

    try {
      const res = await fetch("/api/v1/me/page", {
        method: "PUT",
        credentials: "include",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          slug,
          title,
          description,
          theme_json: { preset: themePreset, accent: themeAccent },
          comment_prefix: commentPrefix,
          max_nick_len: maxNickLen,
          max_msg_len: maxMsgLen,
          is_published: isPublished,
        }),
      });
      const json = (await res.json()) as MeResponse & { error?: string };
      if (!res.ok) {
        setNotice({ type: "err", text: json.error ?? "Не удалось сохранить настройки" });
        return;
      }
      setMe(json);
      syncPageFields(json);
      setNotice({ type: "ok", text: "Настройки донат-страницы сохранены" });
    } finally {
      setPageBusy(false);
    }
  }

  async function handleLogout(all: boolean) {
    const endpoint = all ? "/api/v1/auth/logout-all" : "/api/v1/auth/logout";
    await fetch(endpoint, { method: "POST", credentials: "include" });
    setMe(null);
    setAuditLogs([]);
  }

  async function handleDeleteAccount() {
    const confirmed = window.confirm(
      "Удалить аккаунт DiDonate безвозвратно? Будут удалены профиль, настройки страницы, сохранённые на сервере карты, сессии и журнал изменений. Это действие нельзя отменить."
    );
    if (!confirmed) return;
    setAccountBusy(true);
    setNotice(null);
    try {
      const res = await fetch("/api/v1/me", {
        method: "DELETE",
        credentials: "include",
      });
      if (!res.ok) {
        let message = "Не удалось удалить аккаунт";
        try {
          const json = (await res.json()) as { error?: string };
          if (json.error) message = json.error;
        } catch {
          // ignore parse errors
        }
        setNotice({ type: "err", text: message });
        return;
      }
      setMe(null);
      setAuditLogs([]);
      setNotice({ type: "ok", text: "Аккаунт удалён" });
    } finally {
      setAccountBusy(false);
    }
  }

  async function handleChangeStorageMode(mode: "server" | "app_only") {
    const confirmed = window.confirm(
      mode === "app_only"
        ? me && me.payment_methods.length > 0
          ? "Перейти в режим «Только через приложение»? Приложение DiDonate должно быть запущено и уже иметь все карты: после подтверждения сервер удалит номера карт из своей базы. Пока приложение выключено, страница доната будет показывать «Стример не в сети»."
          : "Перейти в режим «Только через приложение»? Сервер перестанет хранить номера карт. Пока приложение выключено, страница доната будет показывать «Стример не в сети»."
        : "Перейти в режим «На сервере»? Номера карт снова будут храниться в базе данных сервера. Карты из приложения нужно будет импортировать на сайт заново."
    );
    if (!confirmed) return;
    setStorageModeBusy(true);
    try {
      const res = await fetch("/api/v1/me/storage-mode", {
        method: "PUT",
        credentials: "include",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ mode }),
      });
      const json = (await res.json()) as { error?: string };
      if (!res.ok) {
        setNotice({ type: "err", text: json.error ?? "Не удалось изменить режим хранения карт" });
        return;
      }
      setNotice({
        type: "ok",
        text:
          mode === "app_only"
            ? "Режим хранения карт изменён: только через приложение"
            : "Режим хранения карт изменён: на сервере",
      });
      await loadAll();
    } catch {
      setNotice({ type: "err", text: "Не удалось связаться с сервером" });
    } finally {
      setStorageModeBusy(false);
    }
  }

  async function handleCopyPublicUrl() {
    if (!publicUrl) return;
    try {
      await navigator.clipboard.writeText(publicUrl);
      setCopiedLink(true);
      setTimeout(() => setCopiedLink(false), 1800);
    } catch {
      setCopiedLink(false);
    }
  }

  if (loading) {
    return (
      <main className="mx-auto max-w-4xl px-5 py-16 text-center text-slate-400">
        Загрузка личного кабинета...
      </main>
    );
  }

  if (!me) {
    return (
      <main className="mx-auto max-w-xl px-5 py-16">
        <div className="rounded-3xl border border-slate-800 bg-slate-900/80 p-8 text-center shadow-2xl">
          <h1 className="text-2xl font-bold text-white">Личный кабинет DiDonate</h1>
          <p className="mt-2 text-sm text-slate-400">
            Войдите через Twitch, чтобы настроить свою страницу донатов и добавить карты банков.
          </p>
          {authError && (
            <div className="mt-4 rounded-xl border border-rose-500/40 bg-rose-500/10 p-3 text-xs text-rose-300">
              Авторизация не завершена ({authError}). Попробуйте войти ещё раз.
            </div>
          )}
          <div className="mt-6 flex flex-col gap-3">
            <a
              href="/api/v1/auth/twitch"
              className="rounded-xl bg-violet-600 px-5 py-3 text-sm font-semibold text-white transition hover:bg-violet-500"
            >
              Войти через Twitch
            </a>
            <Link
              href="/"
              className="rounded-xl border border-slate-700 px-5 py-2.5 text-sm text-slate-300 hover:border-slate-500"
            >
              На главную
            </Link>
          </div>
        </div>
      </main>
    );
  }

  const storageMode = me.user.card_storage_mode;
  const storageModeLabel =
    storageMode === "server"
      ? "На сервере"
      : storageMode === "app_only"
        ? "Только через приложение"
        : "не выбран";

  return (
    <main className="mx-auto max-w-5xl px-5 py-8">
      <header className="mb-6 flex flex-wrap items-center justify-between gap-4 rounded-2xl border border-slate-800 bg-slate-900/75 p-4">
        <div className="flex items-center gap-3">
          {me.user.avatar_url && (
            <img
              src={me.user.avatar_url}
              alt={me.user.display_name}
              className="h-11 w-11 rounded-full border border-violet-500/40"
              referrerPolicy="no-referrer"
            />
          )}
          <div>
            <div className="font-semibold text-white">{me.user.display_name}</div>
            <div className="text-xs text-slate-400">@{me.user.twitch_login}</div>
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            onClick={handleCopyPublicUrl}
            className="rounded-xl border border-slate-700 bg-slate-950 px-3 py-2 text-xs text-slate-200 hover:border-slate-500"
          >
            {copiedLink ? "✓ Ссылка скопирована" : `Копировать /u/${me.user.slug}`}
          </button>
          <Link
            href={`/u/${me.user.slug}`}
            target="_blank"
            className="rounded-xl bg-emerald-600 px-3.5 py-2 text-xs font-semibold text-white hover:bg-emerald-500"
          >
            Открыть страницу доната ↗
          </Link>
          <button
            type="button"
            onClick={() => void handleLogout(false)}
            className="rounded-xl border border-slate-700 px-3 py-2 text-xs text-slate-300 hover:border-rose-500/50 hover:text-rose-300"
          >
            Выйти
          </button>
        </div>
      </header>

      {storageMode === null && (
        <div className="mb-6 flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-amber-500/40 bg-amber-500/10 p-4">
          <div>
            <div className="text-sm font-semibold text-amber-100">
              Выберите, как хранить карты
            </div>
            <p className="mt-1 text-xs text-amber-200/80">
              Пока режим хранения не выбран, ваша страница доната не публикуется.
            </p>
          </div>
          <Link
            href="/onboarding/storage"
            className="rounded-xl bg-amber-500 px-4 py-2 text-xs font-semibold text-slate-950 hover:bg-amber-400"
          >
            Выбрать режим
          </Link>
        </div>
      )}

      <nav className="mb-6 flex flex-wrap gap-2">
        {[
          { id: "cards" as const, label: `Банки и карты (${me.payment_methods.length})` },
          { id: "page" as const, label: "Страница доната" },
          { id: "desktop" as const, label: "Приложение (OBS / Банки)" },
          { id: "security" as const, label: "Безопасность и аудит" },
        ].map((item) => (
          <button
            key={item.id}
            type="button"
            onClick={() => setTab(item.id)}
            className={`rounded-xl border px-4 py-2 text-sm font-medium transition ${
              tab === item.id
                ? "border-violet-500 bg-violet-600/20 text-white"
                : "border-slate-800 bg-slate-900/60 text-slate-400 hover:text-slate-200"
            }`}
          >
            {item.label}
          </button>
        ))}
      </nav>

      {notice && (
        <div
          className={`mb-5 rounded-xl border px-4 py-3 text-sm ${
            notice.type === "ok"
              ? "border-emerald-500/40 bg-emerald-500/10 text-emerald-200"
              : "border-rose-500/40 bg-rose-500/10 text-rose-200"
          }`}
        >
          {notice.text}
        </div>
      )}

      {tab === "cards" && storageMode === null && (
        <div className="rounded-2xl border border-slate-800 bg-slate-900/70 p-8 text-center">
          <h2 className="text-base font-semibold text-white">Сначала выберите режим хранения</h2>
          <p className="mt-2 text-sm text-slate-400">
            От этого зависит, где будут храниться номера карт: на сервере или только в приложении.
          </p>
          <Link
            href="/onboarding/storage"
            className="mt-4 inline-block rounded-xl bg-violet-600 px-5 py-2.5 text-sm font-semibold text-white hover:bg-violet-500"
          >
            Выбрать режим
          </Link>
        </div>
      )}

      {tab === "cards" && storageMode === "app_only" && (
        <div className="rounded-2xl border border-slate-800 bg-slate-900/70 p-8 text-center">
          <h2 className="text-base font-semibold text-white">
            Карты хранятся только в приложении
          </h2>
          <p className="mt-2 text-sm leading-relaxed text-slate-400">
            Сервер не хранит номера карт в этом режиме. Реквизиты добавляются в десктопном
            приложении DiDonate и публикуются на странице, пока приложение запущено. Пока
            приложение выключено, страница показывает «Стример сейчас не в сети».
          </p>
          <p className="mt-2 text-xs text-slate-500">
            Поддержка добавления карт в приложении появится в следующих обновлениях.
          </p>
        </div>
      )}

      {tab === "cards" && storageMode === "server" && (
        <div className="grid gap-6 lg:grid-cols-5">
          <form
            onSubmit={handleAddCard}
            className="rounded-2xl border border-slate-800 bg-slate-900/70 p-5 lg:col-span-2"
          >
            <h2 className="mb-4 text-base font-semibold text-white">Добавить банковскую карту</h2>

            <div className="space-y-3">
              <label className="block">
                <span className="mb-1 block text-xs text-slate-400">Банк</span>
                <select
                  value={newBankCode}
                  onChange={(e) => setNewBankCode(e.target.value)}
                  className="w-full rounded-xl border border-slate-700 bg-slate-950 px-3 py-2.5 text-sm text-white outline-none focus:border-violet-500"
                >
                  {banks.map((b) => (
                    <option key={b.code} value={b.code}>
                      {b.name} (коммент до {b.max_comment_length} симв.)
                    </option>
                  ))}
                </select>
              </label>

              {newBankCode === "custom" && (
                <label className="block">
                  <span className="mb-1 block text-xs text-slate-400">Название банка</span>
                  <input
                    type="text"
                    maxLength={40}
                    value={newCustomBankName}
                    onChange={(e) => setNewCustomBankName(e.target.value)}
                    placeholder="Например: Почта Банк"
                    className="w-full rounded-xl border border-slate-700 bg-slate-950 px-3 py-2.5 text-sm text-white outline-none focus:border-violet-500"
                  />
                </label>
              )}

              <label className="block">
                <span className="mb-1 block text-xs text-slate-400">
                  Номер карты (только 16–19 цифр, без CVV и срока)
                </span>
                <input
                  type="text"
                  inputMode="numeric"
                  value={newCardNumber}
                  onChange={(e) => setNewCardNumber(e.target.value)}
                  placeholder="2200 7000 0000 0000"
                  className="w-full rounded-xl border border-slate-700 bg-slate-950 px-3 py-2.5 font-mono text-sm text-white outline-none focus:border-violet-500"
                />
                {newCardNumber.trim() && (
                  <span
                    className={`mt-1 block text-xs ${
                      cardValidation.valid ? "text-emerald-400" : "text-amber-300"
                    }`}
                  >
                    {cardValidation.valid
                      ? `✓ ${paymentSystemLabel(cardValidation.paymentSystem)} · ${cardValidation.formatted}`
                      : cardValidation.error}
                  </span>
                )}
              </label>

              <label className="block">
                <span className="mb-1 block text-xs text-slate-400">
                  Имя и фамилия получателя (опционально, для проверки)
                </span>
                <input
                  type="text"
                  maxLength={64}
                  value={newRecipient}
                  onChange={(e) => setNewRecipient(e.target.value)}
                  placeholder="Например: Иван И. или Иван Иванов"
                  className="w-full rounded-xl border border-slate-700 bg-slate-950 px-3 py-2.5 text-sm text-white outline-none focus:border-violet-500"
                />
              </label>
            </div>

            <div className="mt-4 rounded-xl border border-amber-500/25 bg-amber-500/5 p-3 text-xs leading-relaxed text-amber-200/90">
              Никогда не вводите срок действия или CVV/CVC. Для приёма донатов рекомендуется
              использовать отдельную дебетовую карту.
            </div>

            <button
              type="submit"
              disabled={cardBusy}
              className="mt-4 w-full rounded-xl bg-violet-600 py-2.5 text-sm font-semibold text-white transition hover:bg-violet-500 disabled:opacity-60"
            >
              {cardBusy ? "Сохранение..." : "Добавить карту"}
            </button>
          </form>

          <div className="rounded-2xl border border-slate-800 bg-slate-900/70 p-5 lg:col-span-3">
            <h2 className="mb-4 text-base font-semibold text-white">Подключённые карты</h2>
            {me.payment_methods.length === 0 ? (
              <div className="rounded-xl border border-dashed border-slate-700 p-8 text-center text-sm text-slate-400">
                Пока нет ни одной карты. Добавьте первую карту слева, чтобы зрители могли выбирать
                банк на вашей странице.
              </div>
            ) : (
              <div className="space-y-3">
                {me.payment_methods.map((card, idx) => (
                  <div
                    key={card.id}
                    className={`rounded-xl border p-4 transition ${
                      card.is_enabled
                        ? "border-slate-700 bg-slate-950/70"
                        : "border-slate-800/70 bg-slate-950/30 opacity-60"
                    }`}
                  >
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <div className="flex items-center gap-2.5">
                        <span
                          className="h-3 w-3 rounded-full"
                          style={{ backgroundColor: card.accent_color }}
                        />
                        <span className="font-semibold text-white">{card.bank_name}</span>
                        <span className="rounded bg-slate-800 px-2 py-0.5 text-[11px] text-slate-300">
                          {paymentSystemLabel(card.payment_system)}
                        </span>
                      </div>

                      <div className="flex items-center gap-1.5">
                        <button
                          type="button"
                          onClick={() => void handleMoveCard(idx, -1)}
                          disabled={idx === 0}
                          className="rounded-lg border border-slate-700 px-2 py-1 text-xs text-slate-300 disabled:opacity-30"
                        >
                          ↑
                        </button>
                        <button
                          type="button"
                          onClick={() => void handleMoveCard(idx, 1)}
                          disabled={idx === me.payment_methods.length - 1}
                          className="rounded-lg border border-slate-700 px-2 py-1 text-xs text-slate-300 disabled:opacity-30"
                        >
                          ↓
                        </button>
                        <button
                          type="button"
                          onClick={() => void handleToggleCard(card)}
                          className="rounded-lg border border-slate-700 px-2.5 py-1 text-xs text-slate-200 hover:border-slate-500"
                        >
                          {card.is_enabled ? "Скрыть" : "Показать"}
                        </button>
                        <button
                          type="button"
                          onClick={() => void handleDeleteCard(card)}
                          className="rounded-lg border border-rose-500/30 px-2.5 py-1 text-xs text-rose-300 hover:bg-rose-500/10"
                        >
                          Удалить
                        </button>
                      </div>
                    </div>

                    <div className="mt-2 font-mono text-sm text-emerald-300">
                      {card.formatted_card}
                    </div>
                    {card.recipient_name && (
                      <div className="mt-1 text-xs text-slate-400">
                        Получатель: {card.recipient_name}
                      </div>
                    )}
                  </div>
                ))}
              </div>
            )}
          </div>
        </div>
      )}

      {tab === "page" && (
        <form
          onSubmit={handleSavePage}
          className="rounded-2xl border border-slate-800 bg-slate-900/70 p-6"
        >
          <div className="grid gap-4 sm:grid-cols-2">
            <label className="block">
              <span className="mb-1 block text-xs text-slate-400">Адрес страницы (slug)</span>
              <div className="flex items-center rounded-xl border border-slate-700 bg-slate-950 px-3">
                <span className="text-xs text-slate-500">di.mjkey.ru/u/</span>
                <input
                  type="text"
                  value={slug}
                  onChange={(e) => setSlug(e.target.value)}
                  className="w-full bg-transparent py-2.5 pl-1 text-sm text-white outline-none"
                />
              </div>
            </label>

            <label className="block">
              <span className="mb-1 block text-xs text-slate-400">Заголовок страницы</span>
              <input
                type="text"
                maxLength={80}
                value={title}
                onChange={(e) => setTitle(e.target.value)}
                className="w-full rounded-xl border border-slate-700 bg-slate-950 px-3 py-2.5 text-sm text-white outline-none focus:border-violet-500"
              />
            </label>
          </div>

          <label className="mt-4 block">
            <span className="mb-1 block text-xs text-slate-400">Приветственный текст</span>
            <textarea
              rows={3}
              maxLength={500}
              value={description}
              onChange={(e) => setDescription(e.target.value)}
              placeholder="Спасибо за поддержку стрима!"
              className="w-full rounded-xl border border-slate-700 bg-slate-950 px-3 py-2.5 text-sm text-white outline-none focus:border-violet-500"
            />
          </label>

          <div className="mt-4 grid gap-4 sm:grid-cols-2">
            <label className="block">
              <span className="mb-1 block text-xs text-slate-400">Префикс комментария</span>
              <input
                type="text"
                maxLength={64}
                value={commentPrefix}
                onChange={(e) => setCommentPrefix(e.target.value)}
                className="w-full rounded-xl border border-slate-700 bg-slate-950 px-3 py-2.5 text-sm text-white outline-none focus:border-violet-500"
              />
            </label>

            <div className="grid grid-cols-2 gap-4">
              <label className="block">
                <span className="mb-1 block text-xs text-slate-400">Тема</span>
                <select
                  value={themePreset}
                  onChange={(e) => setThemePreset(e.target.value)}
                  className="w-full rounded-xl border border-slate-700 bg-slate-950 px-3 py-2.5 text-sm text-white outline-none focus:border-violet-500"
                >
                  {THEME_PRESETS.map((t) => (
                    <option key={t.id} value={t.id}>
                      {t.label}
                    </option>
                  ))}
                </select>
              </label>

              <label className="block">
                <span className="mb-1 block text-xs text-slate-400">Акцент</span>
                <input
                  type="color"
                  value={themeAccent}
                  onChange={(e) => setThemeAccent(e.target.value)}
                  className="h-[42px] w-full cursor-pointer rounded-xl border border-slate-700 bg-slate-950 p-1"
                />
              </label>
            </div>
          </div>

          <div className="mt-4 flex flex-wrap items-center justify-between gap-4 border-t border-slate-800 pt-4">
            <label className="flex items-center gap-2 text-sm text-slate-300">
              <input
                type="checkbox"
                checked={isPublished}
                onChange={(e) => setIsPublished(e.target.checked)}
                className="h-4 w-4 rounded"
              />
              Публичная страница доната включена
            </label>

            <button
              type="submit"
              disabled={pageBusy}
              className="rounded-xl bg-violet-600 px-6 py-2.5 text-sm font-semibold text-white hover:bg-violet-500 disabled:opacity-60"
            >
              {pageBusy ? "Сохранение..." : "Сохранить настройки"}
            </button>
          </div>
        </form>
      )}

      {tab === "desktop" && (
        <div className="rounded-2xl border border-slate-800 bg-slate-900/70 p-6">
          <h2 className="text-lg font-semibold text-white">Десктопный клиент DiDonate (Rust)</h2>
          <p className="mt-2 text-sm leading-relaxed text-slate-300">
            Десктопное приложение локально отслеживает входящие переводы в вашем онлайн-банке,
            показывает настраиваемые OBS-виджеты (AlertBox, TTS, цели) и отправляет алерты в
            DonationAlerts API без хранения банковских данных на сервере.
          </p>
          <div className="mt-4 flex flex-wrap gap-3">
            <a
              href="https://github.com/MjKey/DiDonate/actions"
              target="_blank"
              rel="noopener noreferrer"
              className="rounded-xl bg-violet-600 px-4 py-2.5 text-sm font-semibold text-white hover:bg-violet-500"
            >
              Скачать сборку Windows (GitHub Actions Artifacts)
            </a>
          </div>
        </div>
      )}

      {tab === "security" && (
        <div className="space-y-5">
          <div className="rounded-2xl border border-slate-800 bg-slate-900/70 p-5">
            <h2 className="text-base font-semibold text-white">Хранение номеров карт</h2>
            <p className="mt-1 text-sm text-slate-300">
              Текущий режим: <strong className="text-white">{storageModeLabel}</strong>
            </p>
            <p className="mt-1 text-xs leading-relaxed text-slate-400">
              {storageMode === "server" &&
                "Номера карт хранятся в базе данных сервера, поэтому страница доната работает даже при выключенном приложении."}
              {storageMode === "app_only" &&
                "Номеров карт нет в базе данных сервера: они хранятся на вашем ПК и передаются в оперативную память сервера, пока приложение запущено."}
              {storageMode === null &&
                "Режим ещё не выбран. Пока он не выбран, страница доната не публикуется."}
            </p>
            <div className="mt-4 flex flex-wrap items-center gap-3">
              {storageMode === null && (
                <Link
                  href="/onboarding/storage"
                  className="rounded-xl bg-violet-600 px-4 py-2 text-xs font-semibold text-white hover:bg-violet-500"
                >
                  Выбрать режим
                </Link>
              )}
              {storageMode === "server" && (
                <>
                  <button
                    type="button"
                    onClick={() => void handleChangeStorageMode("app_only")}
                    disabled={
                      storageModeBusy ||
                      (me.payment_methods.length > 0 &&
                        !storageModeState?.can_switch_to_app_only)
                    }
                    className="rounded-xl border border-amber-500/40 bg-amber-500/10 px-4 py-2 text-xs font-semibold text-amber-200 hover:bg-amber-500/20 disabled:cursor-not-allowed disabled:opacity-50"
                  >
                    Перейти на «Только через приложение»
                  </button>
                  {me.payment_methods.length > 0 && (
                    <span className="text-xs text-slate-400">
                      {storageModeState?.can_switch_to_app_only ? (
                        "Приложение подключено и получило все карты — карты можно убрать с сервера."
                      ) : storageModeState?.app_online ? (
                        "Приложение подключено, но ещё не синхронизировало актуальный список карт. Обновите данные в приложении и повторите."
                      ) : (
                        "Чтобы убрать карты с сервера, запустите приложение DiDonate и дождитесь синхронизации карт."
                      )}
                    </span>
                  )}
                </>
              )}
              {storageMode === "app_only" && (
                <>
                  <button
                    type="button"
                    onClick={() => void handleChangeStorageMode("server")}
                    disabled={storageModeBusy}
                    className="rounded-xl border border-slate-700 px-4 py-2 text-xs font-semibold text-slate-200 hover:border-slate-500 disabled:cursor-not-allowed disabled:opacity-50"
                  >
                    Перейти на «На сервере»
                  </button>
                  <span className="text-xs text-slate-400">
                    {me.payment_methods.length > 0
                      ? "Карты останутся в режиме приложения, пока вы не импортируете их в режим «На сервере»."
                      : "Импорт карт из приложения в режим «На сервере» выполняется из самого приложения DiDonate."}
                  </span>
                </>
              )}
            </div>
          </div>

          <div className="flex flex-wrap items-center justify-between gap-4 rounded-2xl border border-slate-800 bg-slate-900/70 p-5">
            <div>
              <h2 className="text-base font-semibold text-white">Активные сессии</h2>
              <p className="text-xs text-slate-400">
                Сервер хранит только SHA-256 хэши сессий и не запрашивает ваш email или банковские
                доступы.
              </p>
            </div>
            <button
              type="button"
              onClick={() => void handleLogout(true)}
              className="rounded-xl border border-rose-500/40 bg-rose-500/10 px-4 py-2 text-xs font-semibold text-rose-300 hover:bg-rose-500/20"
            >
              Завершить все сессии
            </button>
          </div>

          <div className="rounded-2xl border border-rose-500/30 bg-rose-500/5 p-5">
            <h2 className="text-base font-semibold text-rose-200">Удаление аккаунта</h2>
            <p className="mt-1 text-xs leading-relaxed text-slate-400">
              Полностью удалит аккаунт DiDonate и все связанные данные на сервере: профиль, настройки
              страницы, сохранённые на сервере карты, сессии и журнал изменений. Действие
              необратимо. Если приложение DiDonate хранит карты локально в режиме «Только через
              приложение», удалите их в самом приложении до удаления аккаунта.
            </p>
            <button
              type="button"
              onClick={() => void handleDeleteAccount()}
              disabled={accountBusy}
              className="mt-4 rounded-xl border border-rose-500/50 bg-rose-600/80 px-4 py-2 text-xs font-semibold text-white hover:bg-rose-500 disabled:cursor-not-allowed disabled:opacity-50"
            >
              {accountBusy ? "Удаление..." : "Удалить аккаунт"}
            </button>
          </div>

          <div className="rounded-2xl border border-slate-800 bg-slate-900/70 p-5">
            <h2 className="mb-3 text-base font-semibold text-white">Журнал изменений карт</h2>
            {auditLogs.length === 0 ? (
              <p className="text-sm text-slate-400">Записей пока нет.</p>
            ) : (
              <div className="space-y-2 text-xs">
                {auditLogs.map((entry) => (
                  <div
                    key={entry.id}
                    className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-slate-800 bg-slate-950/60 px-3 py-2"
                  >
                    <span className="font-mono text-violet-300">{entry.action}</span>
                    <span className="font-mono text-slate-400">
                      {JSON.stringify(entry.meta_json)}
                    </span>
                    <span className="text-slate-500">
                      {new Date(entry.created_at).toLocaleString("ru-RU")}
                    </span>
                  </div>
                ))}
              </div>
            )}
          </div>
        </div>
      )}
    </main>
  );
}
