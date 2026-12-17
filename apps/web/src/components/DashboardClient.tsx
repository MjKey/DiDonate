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
  { id: "peach", label: "Studio Peach" },
  { id: "midnight", label: "Midnight" },
  { id: "cyber", label: "Cyberpunk" },
  { id: "emerald", label: "Emerald" },
  { id: "crimson", label: "Crimson" },
];

function formatAuditAction(action: string): string {
  switch (action) {
    case "payment_method_created":
    case "card_added":
      return "Добавлена карта";
    case "payment_method_updated":
    case "card_updated":
      return "Обновлена карта";
    case "payment_method_deleted":
    case "card_deleted":
      return "Удалена карта";
    case "payment_methods_reordered":
    case "cards_reordered":
      return "Изменён порядок карт";
    case "storage_mode_changed":
      return "Изменён режим хранения карт";
    case "page_updated":
      return "Обновлены настройки страницы";
    default:
      return action;
  }
}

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
  const [themePreset, setThemePreset] = useState("peach");
  const [themeAccent, setThemeAccent] = useState("#F47153");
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
    setThemePreset(data.page.theme_json?.preset ?? "peach");
    setThemeAccent(data.page.theme_json?.accent ?? "#F47153");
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
      setNotice({ type: "err", text: cardValidation.error ?? "Проверьте точность номера карты" });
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
      "Удалить аккаунт DiDonate? Будут удалены профиль, настройки страницы, сохранённые на сервере карты и активные сессии. Это действие нельзя отменить."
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
          ? "Перейти в режим «Только через приложение»? Приложение DiDonate должно быть запущено: сервер удалит номера карт из базы сайта, а страница доната будет работать только при запущенном приложении."
          : "Перейти в режим «Только через приложение»? Сервер перестанет хранить номера карт, а страница доната будет работать только при запущенном приложении."
        : "Перейти в режим «На сервере»? Номера карт будут храниться на сервере, чтобы донатить можно было в любое время."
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
      <main className="mx-auto w-full max-w-4xl flex-1 px-5 pb-16 pt-28 text-center text-sm text-[var(--ink-muted)]">
        Загрузка личного кабинета...
      </main>
    );
  }

  if (!me) {
    return (
      <main className="mx-auto flex w-full max-w-xl flex-1 items-center px-5 pb-16 pt-28">
        <div className="surface w-full p-8 text-center">
          <h1 className="font-display text-2xl font-bold text-[var(--ink-primary)]">
            Личный кабинет DiDonate
          </h1>
          <p className="mt-2 text-sm text-[var(--ink-secondary)]">
            Войдите через Twitch, чтобы настроить свою страницу донатов и добавить карты.
          </p>
          {authError && (
            <div className="mt-4 rounded-xl border border-[var(--danger)] bg-[var(--danger-soft)] p-3 text-xs text-[var(--ink-primary)]">
              Авторизация не завершена ({authError}). Попробуйте войти ещё раз.
            </div>
          )}
          <div className="mt-6 flex flex-col gap-3">
            <a href="/api/v1/auth/twitch" className="btn-primary px-5 py-3 text-sm">
              Войти через Twitch
            </a>
            <Link href="/" className="btn-secondary px-5 py-2.5 text-sm">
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
    <main className="mx-auto w-full max-w-6xl flex-1 px-4 pb-12 pt-20 sm:px-5 sm:pb-14 sm:pt-28">
      <div className="surface mb-6 flex flex-col gap-4 p-4 sm:flex-row sm:flex-wrap sm:items-center sm:justify-between sm:p-5">
        <div className="flex min-w-0 items-center gap-3.5">
          {me.user.avatar_url && (
            <img
              src={me.user.avatar_url}
              alt={me.user.display_name}
              className="h-12 w-12 shrink-0 rounded-full border border-[var(--border-strong)]"
              referrerPolicy="no-referrer"
            />
          )}
          <div className="min-w-0">
            <div className="truncate font-display font-bold text-[var(--ink-primary)]">
              {me.user.display_name}
            </div>
            <div className="truncate text-xs text-[var(--ink-muted)]">@{me.user.twitch_login}</div>
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            onClick={handleCopyPublicUrl}
            className="btn-secondary px-3 py-2 text-xs sm:px-3.5"
          >
            {copiedLink ? "Ссылка скопирована" : `Копировать /u/${me.user.slug}`}
          </button>
          <Link
            href={`/u/${me.user.slug}`}
            target="_blank"
            className="btn-primary px-3.5 py-2 text-xs sm:px-4"
          >
            Открыть страницу доната
          </Link>
          <button
            type="button"
            onClick={() => void handleLogout(false)}
            className="btn-secondary px-3 py-2 text-xs hover:border-[var(--danger)] hover:text-[var(--danger)] sm:px-3.5"
          >
            Выйти
          </button>
        </div>
      </div>

      {storageMode === null && (
        <div className="mb-6 flex flex-col gap-3 rounded-xl border border-[var(--accent)] bg-[var(--accent-soft)] p-4 sm:flex-row sm:flex-wrap sm:items-center sm:justify-between">
          <div>
            <div className="text-sm font-semibold text-[var(--ink-primary)]">
              Выберите, как хранить карты
            </div>
            <p className="mt-1 text-xs text-[var(--ink-secondary)]">
              Пока режим хранения не выбран, ваша страница доната скрыта.
            </p>
          </div>
          <Link href="/onboarding/storage" className="btn-primary w-full px-4 py-2 text-xs sm:w-auto">
            Выбрать режим
          </Link>
        </div>
      )}

      <nav className="mb-6 flex flex-wrap gap-2">
        {[
          { id: "cards" as const, label: `Банки и карты (${me.payment_methods.length})` },
          { id: "page" as const, label: "Страница доната" },
          { id: "desktop" as const, label: "Приложение (OBS / Банки)" },
          { id: "security" as const, label: "Доступ и хранение" },
        ].map((item) => (
          <button
            key={item.id}
            type="button"
            onClick={() => setTab(item.id)}
            className={`rounded-lg border px-3 py-2 text-xs font-medium transition-colors sm:px-4 sm:text-sm ${
              tab === item.id
                ? "border-[var(--accent)] bg-[var(--accent-soft)] text-[var(--ink-primary)]"
                : "border-[var(--border-subtle)] bg-[var(--bg-surface)] text-[var(--ink-secondary)] hover:border-[var(--border-strong)] hover:text-[var(--ink-primary)]"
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
              ? "border-[var(--ok)] bg-[var(--ok-soft)] text-[var(--ink-primary)]"
              : "border-[var(--danger)] bg-[var(--danger-soft)] text-[var(--ink-primary)]"
          }`}
        >
          {notice.text}
        </div>
      )}

      {tab === "cards" && storageMode === null && (
        <div className="surface p-6 text-center sm:p-8">
          <h2 className="font-display text-base font-semibold text-[var(--ink-primary)]">
            Сначала выберите режим хранения
          </h2>
          <p className="mt-2 text-sm text-[var(--ink-secondary)]">
            От этого зависит, где будут храниться номера карт: на сервере или только в приложении.
          </p>
          <Link href="/onboarding/storage" className="btn-primary mt-4 px-5 py-2.5 text-sm">
            Выбрать режим
          </Link>
        </div>
      )}

      {tab === "cards" && storageMode === "app_only" && (
        <div className="surface p-6 text-center sm:p-8">
          <h2 className="font-display text-base font-bold text-[var(--ink-primary)]">
            Карты хранятся только в приложении
          </h2>
          <p className="mx-auto mt-2 max-w-xl text-sm leading-relaxed text-[var(--ink-secondary)]">
            В этом режиме карты добавляются и управляются прямо в десктопном приложении DiDonate во
            вкладке «Аккаунт и карты». Пока приложение открыто на вашем ПК, зрители видят выбранные
            реквизиты на вашей странице.
          </p>
        </div>
      )}

      {tab === "cards" && storageMode === "server" && (
        <div className="grid gap-6 lg:grid-cols-5">
          <form onSubmit={handleAddCard} className="surface p-4 sm:p-6 lg:col-span-2">
            <h2 className="font-display mb-4 text-base font-bold text-[var(--ink-primary)]">
              Добавить банковскую карту
            </h2>

            <div className="space-y-3.5">
              <label className="block min-w-0">
                <span className="mb-1 block text-xs text-[var(--ink-muted)]">Банк</span>
                <select
                  value={newBankCode}
                  onChange={(e) => setNewBankCode(e.target.value)}
                  className="field w-full px-3 py-2.5 text-base sm:text-sm"
                >
                  {banks.map((b) => (
                    <option
                      key={b.code}
                      value={b.code}
                      className="bg-[var(--bg-surface)] text-[var(--ink-primary)]"
                    >
                      {b.name} (коммент до {b.max_comment_length} симв.)
                    </option>
                  ))}
                </select>
              </label>

              {newBankCode === "custom" && (
                <label className="block min-w-0">
                  <span className="mb-1 block text-xs text-[var(--ink-muted)]">Название банка</span>
                  <input
                    type="text"
                    maxLength={40}
                    value={newCustomBankName}
                    onChange={(e) => setNewCustomBankName(e.target.value)}
                    placeholder="Например: Почта Банк"
                    className="field w-full px-3 py-2.5 text-base sm:text-sm"
                  />
                </label>
              )}

              <label className="block min-w-0">
                <span className="mb-1 block text-xs text-[var(--ink-muted)]">
                  Номер карты (без срока и CVV)
                </span>
                <input
                  type="text"
                  inputMode="numeric"
                  value={newCardNumber}
                  onChange={(e) => setNewCardNumber(e.target.value)}
                  placeholder="2200 7000 0000 0000"
                  className="field tabular-mono w-full px-3 py-2.5 text-base sm:text-sm"
                />
                {newCardNumber.trim() && (
                  <span
                    className={`mt-1 block text-xs ${
                      cardValidation.valid ? "text-[var(--ok)]" : "text-[var(--accent)]"
                    }`}
                  >
                    {cardValidation.valid
                      ? `${paymentSystemLabel(cardValidation.paymentSystem)} / ${cardValidation.formatted}`
                      : cardValidation.error}
                  </span>
                )}
              </label>

              <label className="block min-w-0">
                <span className="mb-1 block text-xs text-[var(--ink-muted)]">
                  Имя получателя (необязательно)
                </span>
                <input
                  type="text"
                  maxLength={64}
                  value={newRecipient}
                  onChange={(e) => setNewRecipient(e.target.value)}
                  placeholder="Например: Иван И."
                  className="field w-full px-3 py-2.5 text-base sm:text-sm"
                />
              </label>
            </div>

            <p className="mt-4 border-t border-[var(--border-subtle)] pt-3 text-xs leading-relaxed text-[var(--ink-muted)]">
              Указывайте только номер карты - срок действия и CVV-код не нужны. Для донатов удобно
              использовать отдельную дебетовую карту.
            </p>

            <button
              type="submit"
              disabled={cardBusy}
              className="btn-primary mt-4 w-full py-2.5 text-sm"
            >
              {cardBusy ? "Сохранение..." : "Добавить карту"}
            </button>
          </form>

          <div className="surface p-4 sm:p-6 lg:col-span-3">
            <h2 className="font-display mb-4 text-base font-bold text-[var(--ink-primary)]">
              Подключённые карты
            </h2>
            {me.payment_methods.length === 0 ? (
              <div className="rounded-xl border border-dashed border-[var(--border-strong)] p-6 text-center text-sm text-[var(--ink-muted)] sm:p-8">
                Пока нет ни одной карты. Добавьте первую карту слева, чтобы зрители могли выбирать
                банк на вашей странице.
              </div>
            ) : (
              <div className="space-y-3">
                {me.payment_methods.map((card, idx) => (
                  <div
                    key={card.id}
                    className={`surface-well p-3.5 sm:p-4 ${card.is_enabled ? "" : "opacity-60"}`}
                  >
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <div className="flex min-w-0 items-center gap-2">
                        <span
                          className="h-3 w-3 shrink-0 rounded-full"
                          style={{ backgroundColor: card.accent_color }}
                        />
                        <span className="truncate font-semibold text-[var(--ink-primary)]">
                          {card.bank_name}
                        </span>
                        <span className="shrink-0 rounded-md border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-0.5 text-[11px] text-[var(--ink-secondary)]">
                          {paymentSystemLabel(card.payment_system)}
                        </span>
                      </div>

                      <div className="flex flex-wrap items-center gap-1.5">
                        <button
                          type="button"
                          onClick={() => void handleMoveCard(idx, -1)}
                          disabled={idx === 0}
                          className="btn-secondary px-2.5 py-1.5 text-xs sm:px-2 sm:py-1"
                        >
                          ↑
                        </button>
                        <button
                          type="button"
                          onClick={() => void handleMoveCard(idx, 1)}
                          disabled={idx === me.payment_methods.length - 1}
                          className="btn-secondary px-2.5 py-1.5 text-xs sm:px-2 sm:py-1"
                        >
                          ↓
                        </button>
                        <button
                          type="button"
                          onClick={() => void handleToggleCard(card)}
                          className="btn-secondary px-2.5 py-1.5 text-xs sm:py-1"
                        >
                          {card.is_enabled ? "Скрыть" : "Показать"}
                        </button>
                        <button
                          type="button"
                          onClick={() => void handleDeleteCard(card)}
                          className="rounded-lg border border-[var(--danger)] bg-[var(--danger-soft)] px-2.5 py-1.5 text-xs font-medium text-[var(--ink-primary)] transition-opacity hover:opacity-90 sm:py-1"
                        >
                          Удалить
                        </button>
                      </div>
                    </div>

                    <div className="tabular-mono mt-2 break-all text-sm text-[var(--ok)]">
                      {card.formatted_card}
                    </div>
                    {card.recipient_name && (
                      <div className="mt-1 text-xs text-[var(--ink-muted)]">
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
        <form onSubmit={handleSavePage} className="surface p-4 sm:p-6">
          <div className="grid gap-4 sm:grid-cols-2">
            <label className="block min-w-0">
              <span className="mb-1 block text-xs text-[var(--ink-muted)]">
                Адрес страницы (slug)
              </span>
              <div className="field flex min-w-0 items-center px-3">
                <span className="tabular-mono shrink-0 text-xs text-[var(--ink-muted)]">
                  di.mjkey.ru/u/
                </span>
                <input
                  type="text"
                  value={slug}
                  onChange={(e) => setSlug(e.target.value)}
                  className="tabular-mono min-w-0 flex-1 bg-transparent py-2.5 pl-1 text-base text-[var(--ink-primary)] outline-none sm:text-sm"
                />
              </div>
            </label>

            <label className="block min-w-0">
              <span className="mb-1 block text-xs text-[var(--ink-muted)]">Заголовок страницы</span>
              <input
                type="text"
                maxLength={80}
                value={title}
                onChange={(e) => setTitle(e.target.value)}
                className="field w-full px-3 py-2.5 text-base sm:text-sm"
              />
            </label>
          </div>

          <label className="mt-4 block min-w-0">
            <span className="mb-1 block text-xs text-[var(--ink-muted)]">Приветственный текст</span>
            <textarea
              rows={3}
              maxLength={500}
              value={description}
              onChange={(e) => setDescription(e.target.value)}
              placeholder="Спасибо за поддержку стрима!"
              className="field w-full px-3 py-2.5 text-base sm:text-sm"
            />
          </label>

          <div className="mt-4 grid gap-4 sm:grid-cols-2">
            <label className="block min-w-0">
              <span className="mb-1 block text-xs text-[var(--ink-muted)]">
                Префикс комментария
              </span>
              <input
                type="text"
                maxLength={64}
                value={commentPrefix}
                onChange={(e) => setCommentPrefix(e.target.value)}
                className="field w-full px-3 py-2.5 text-base sm:text-sm"
              />
            </label>

            <div className="grid grid-cols-2 gap-4">
              <label className="block min-w-0">
                <span className="mb-1 block text-xs text-[var(--ink-muted)]">Тема</span>
                <select
                  value={themePreset}
                  onChange={(e) => setThemePreset(e.target.value)}
                  className="field w-full px-3 py-2.5 text-base sm:text-sm"
                >
                  {THEME_PRESETS.map((t) => (
                    <option
                      key={t.id}
                      value={t.id}
                      className="bg-[var(--bg-surface)] text-[var(--ink-primary)]"
                    >
                      {t.label}
                    </option>
                  ))}
                </select>
              </label>

              <label className="block min-w-0">
                <span className="mb-1 block text-xs text-[var(--ink-muted)]">Акцент</span>
                <input
                  type="color"
                  value={themeAccent}
                  onChange={(e) => setThemeAccent(e.target.value)}
                  className="field h-[42px] w-full cursor-pointer p-1"
                />
              </label>
            </div>
          </div>

          <div className="mt-5 flex flex-col gap-4 border-t border-[var(--border-subtle)] pt-4 sm:flex-row sm:flex-wrap sm:items-center sm:justify-between">
            <label className="flex items-center gap-2 text-sm text-[var(--ink-secondary)]">
              <input
                type="checkbox"
                checked={isPublished}
                onChange={(e) => setIsPublished(e.target.checked)}
                className="h-4 w-4 rounded accent-[var(--accent)]"
              />
              Публичная страница доната включена
            </label>

            <button
              type="submit"
              disabled={pageBusy}
              className="btn-primary w-full px-6 py-2.5 text-sm sm:w-auto"
            >
              {pageBusy ? "Сохранение..." : "Сохранить настройки"}
            </button>
          </div>
        </form>
      )}

      {tab === "desktop" && (
        <div className="surface p-4 sm:p-6">
          <h2 className="font-display text-lg font-bold text-[var(--ink-primary)]">
            Десктопный клиент DiDonate для Windows
          </h2>
          <p className="mt-2 max-w-2xl text-sm leading-relaxed text-[var(--ink-secondary)]">
            Приложение локально отслеживает входящие переводы в вашем онлайн-банке, запускает
            OBS-виджеты (AlertBox, озвучку TTS, цели) и при желании дублирует алерты в
            DonationAlerts и Discord.
          </p>
          <div className="mt-5 flex flex-col gap-3 sm:flex-row sm:flex-wrap">
            <a
              href="https://github.com/MjKey/DiDonate/actions"
              target="_blank"
              rel="noopener noreferrer"
              className="btn-primary w-full px-5 py-2.5 text-sm sm:w-auto"
            >
              Скачать для Windows (GitHub Actions)
            </a>
            <Link href="/faq" className="btn-secondary w-full px-5 py-2.5 text-sm sm:w-auto">
              Как устроен мониторинг банков?
            </Link>
          </div>
        </div>
      )}

      {tab === "security" && (
        <div className="space-y-5">
          <div className="surface p-4 sm:p-6">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <h2 className="font-display text-base font-bold text-[var(--ink-primary)]">
                Хранение номеров карт
              </h2>
              <Link
                href="/faq"
                className="text-xs font-medium text-[var(--accent)] hover:text-[var(--accent-hover)]"
              >
                Подробнее в F.A.Q.
              </Link>
            </div>
            <p className="mt-1.5 text-sm text-[var(--ink-secondary)]">
              Текущий режим: <strong className="text-[var(--ink-primary)]">{storageModeLabel}</strong>
            </p>
            <p className="mt-1 text-xs leading-relaxed text-[var(--ink-muted)]">
              {storageMode === "server" &&
                "Номера карт сохранены в базе сайта, поэтому страница доната работает даже при выключенном приложении."}
              {storageMode === "app_only" &&
                "Карты хранятся локально на вашем ПК и отображаются на странице только пока открыто приложение DiDonate."}
              {storageMode === null &&
                "Режим ещё не выбран. Пока он не выбран, страница доната не публикуется."}
            </p>
            <div className="mt-4 flex flex-wrap items-center gap-3">
              {storageMode === null && (
                <Link href="/onboarding/storage" className="btn-primary px-4 py-2 text-xs">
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
                      (me.payment_methods.length > 0 && !storageModeState?.can_switch_to_app_only)
                    }
                    className="btn-secondary px-4 py-2 text-xs"
                  >
                    Перейти на «Только через приложение»
                  </button>
                  {me.payment_methods.length > 0 && (
                    <span className="text-xs text-[var(--ink-muted)]">
                      {storageModeState?.can_switch_to_app_only
                        ? "Приложение подключено - карты можно перенести на ПК."
                        : storageModeState?.app_online
                          ? "Нажмите «Синхронизировать» в приложении и повторите."
                          : "Чтобы перенести карты, запустите приложение DiDonate на ПК."}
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
                    className="btn-secondary px-4 py-2 text-xs"
                  >
                    Перейти на «На сервере»
                  </button>
                  <span className="text-xs text-[var(--ink-muted)]">
                    {me.payment_methods.length > 0
                      ? "Карты останутся в приложении, пока вы не перенесёте их на сайт."
                      : "Перенести карты на сервер можно одной кнопкой в самом приложении DiDonate."}
                  </span>
                </>
              )}
            </div>
          </div>

          <div className="surface flex flex-col gap-4 p-4 sm:flex-row sm:flex-wrap sm:items-center sm:justify-between sm:p-6">
            <div>
              <h2 className="font-display text-base font-bold text-[var(--ink-primary)]">
                Активные сессии
              </h2>
              <p className="mt-1 text-xs text-[var(--ink-muted)]">
                Вы можете завершить вход на всех остальных устройствах и в приложении.
              </p>
            </div>
            <button
              type="button"
              onClick={() => void handleLogout(true)}
              className="w-full rounded-lg border border-[var(--danger)] bg-[var(--danger-soft)] px-4 py-2 text-xs font-semibold text-[var(--ink-primary)] transition-opacity hover:opacity-90 sm:w-auto"
            >
              Выйти со всех устройств
            </button>
          </div>

          <div className="surface p-4 sm:p-6">
            <h2 className="font-display mb-3 text-base font-bold text-[var(--ink-primary)]">
              История действий
            </h2>
            {auditLogs.length === 0 ? (
              <p className="text-sm text-[var(--ink-muted)]">Записей пока нет.</p>
            ) : (
              <div className="divide-y divide-[var(--border-subtle)] border-t border-[var(--border-subtle)] text-xs">
                {auditLogs.map((entry) => (
                  <div
                    key={entry.id}
                    className="flex flex-wrap items-center justify-between gap-2 py-2.5"
                  >
                    <span className="font-medium text-[var(--ink-primary)]">
                      {formatAuditAction(entry.action)}
                    </span>
                    <span className="text-[var(--ink-muted)]">
                      {new Date(entry.created_at).toLocaleString("ru-RU")}
                    </span>
                  </div>
                ))}
              </div>
            )}
          </div>

          <div className="rounded-2xl border border-[var(--danger)] bg-[var(--danger-soft)] p-4 sm:p-6">
            <h2 className="font-display text-base font-bold text-[var(--ink-primary)]">
              Удаление аккаунта
            </h2>
            <p className="mt-1 text-xs leading-relaxed text-[var(--ink-secondary)]">
              Удалит ваш профиль, настройки страницы, сохранённые на сервере карты и активные
              сессии. Действие необратимо.
            </p>
            <button
              type="button"
              onClick={() => void handleDeleteAccount()}
              disabled={accountBusy}
              className="mt-4 w-full rounded-lg bg-[var(--danger)] px-4 py-2 text-xs font-bold text-[var(--accent-ink)] transition-opacity hover:opacity-90 disabled:opacity-50 sm:w-auto"
            >
              {accountBusy ? "Удаление..." : "Удалить аккаунт"}
            </button>
          </div>
        </div>
      )}
    </main>
  );
}
