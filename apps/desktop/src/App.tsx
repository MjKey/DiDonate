import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

interface AppInfo {
  name: string;
  version: string;
  mode: string;
  api_base_url: string;
}

interface BankItem {
  code: string;
  name: string;
  short_name: string;
  max_comment_length: number;
}

interface FormattedComment {
  text: string;
  char_count: number;
  max_chars: number;
  remaining_for_message: number;
}

interface ParsedComment {
  matched_prefix: boolean;
  donor_name: string | null;
  message: string | null;
  is_anonymous: boolean;
}

interface ApiUser {
  id: string;
  twitch_login: string;
  display_name: string;
  avatar_url: string | null;
  slug: string;
  card_storage_mode: string | null;
}

interface ApiPage {
  title: string;
  description: string;
  theme_json: unknown;
  comment_prefix: string;
  max_nick_len: number;
  max_msg_len: number;
  is_published: boolean;
}

interface CachedProfile {
  user: ApiUser;
  page: ApiPage;
  synced_at: string;
}

interface StorageModeResponse {
  card_storage_mode: string | null;
  payment_methods_count: number;
  can_switch_to_app_only: boolean;
  app_online: boolean;
}

interface LocalCard {
  id: string;
  bank_code: string;
  custom_bank_name: string | null;
  card_number: string;
  recipient_name: string | null;
  is_enabled: boolean;
  sort_order: number;
}

interface RelayStatus {
  connected: boolean;
  published_cards: number;
  last_snapshot_ack_at: string | null;
  last_heartbeat_ack_at: string | null;
  last_error: string | null;
  reconnect_attempts: number;
}

interface AccountState {
  authenticated: boolean;
  session_expires_at: string | null;
  profile: CachedProfile | null;
  storage_mode: StorageModeResponse | null;
  cards: LocalCard[];
  relay: RelayStatus;
  cards_warning: string | null;
  last_sync_at: string | null;
  last_sync_error: string | null;
  syncing: boolean;
  publish_enabled: boolean;
  web_url: string;
}

interface FingerprintCheck {
  mode: string | null;
  local_fingerprint: string;
  remote_fingerprint: string | null;
  matches: boolean;
  warning: string | null;
}

type Tab = "account" | "core" | "banks" | "obs" | "integrations";

interface ObsStatus {
  url: string | null;
  error: string | null;
}

interface NormalizedDonation {
  id: string;
  dedup_key: string;
  bank_code: string;
  amount_minor: number;
  currency: string;
  donor_name: string | null;
  message: string | null;
  received_at_iso: string;
}

interface QueuedAlert {
  id: string;
  donation: NormalizedDonation;
  created_at: string;
  attempts: number;
}

interface AlertQueueState {
  paused: boolean;
  current: QueuedAlert | null;
  pending: QueuedAlert[];
  duration_ms: number;
}

interface StoredDonation {
  id: string;
  dedup_key: string;
  bank_code: string;
  amount_minor: number;
  currency: string;
  donor_name: string | null;
  message: string | null;
  raw_comment: string;
  is_anonymous: boolean;
  is_test: boolean;
  moderation_status: string;
  alert_status: string;
  received_at: string;
  created_at: string;
}

interface DisplayAffinityStatus {
  applied: boolean;
  mode: string;
  warning: string | null;
}

interface BankSessionInfo {
  bank_code: string;
  name: string;
  adapter_version: string;
  state: string;
  window_open: boolean;
  window_visible: boolean;
  blur_enabled: boolean;
  stream_safe: DisplayAffinityStatus;
  custom_url: string | null;
  seen_count: number;
  last_event_at: string | null;
  last_error: string | null;
}

interface BankFilterSettings {
  mode: "strict" | "stream_mode";
  min_amount_minor: number;
  max_amount_minor: number;
  monitoring_paused: boolean;
}

interface BanksDashboardState {
  filter: BankFilterSettings;
  banks: BankSessionInfo[];
}

function bankSessionLabel(state: string): string {
  switch (state) {
    case "disconnected":
      return "Отключён";
    case "awaiting_login":
      return "Ожидание входа";
    case "baseline_sync":
      return "Синхронизация базы";
    case "monitoring":
      return "Мониторинг";
    case "session_expired":
      return "Сессия истекла";
    case "error":
      return "Ошибка";
    default:
      return state;
  }
}

function formatMinorAmount(minor: number, currency: string): string {
  const major = Math.trunc(minor / 100);
  const minorPart = Math.abs(minor % 100);
  return minorPart === 0
    ? `${major} ${currency}`
    : `${major}.${String(minorPart).padStart(2, "0")} ${currency}`;
}

function maskObsUrl(url: string): string {
  return url.replace(/(token=)[^&]+/, "$1••••••••••••");
}

function alertStatusLabel(status: string): string {
  switch (status) {
    case "queued":
      return "В очереди";
    case "showing":
      return "Показывается";
    case "shown":
      return "Показан";
    case "skipped":
      return "Пропущен";
    default:
      return status;
  }
}

function maskCard(cardNumber: string): string {
  const digits = cardNumber.replace(/\D/g, "");
  const last4 = digits.slice(-4) || "····";
  return `•••• •••• •••• ${last4}`;
}

function formatDate(value: string | null): string {
  if (!value) return "—";
  const date = new Date(value);
  return Number.isNaN(date.getTime()) ? value : date.toLocaleString("ru-RU");
}

export default function App() {
  const [tab, setTab] = useState<Tab>("account");
  const [appInfo, setAppInfo] = useState<AppInfo | null>(null);
  const [banks, setBanks] = useState<BankItem[]>([]);
  const [bankCode, setBankCode] = useState("tbank");
  const [nick, setNick] = useState("SuperViewer");
  const [msg, setMsg] = useState("Проверка ядра DiDonate!");
  const [formatted, setFormatted] = useState<FormattedComment | null>(null);
  const [parsed, setParsed] = useState<ParsedComment | null>(null);
  const [cardInput, setCardInput] = useState("2202 2012 3456 7895");
  const [cardStatus, setCardStatus] = useState<string>("");

  const [account, setAccount] = useState<AccountState | null>(null);
  const [accountBusy, setAccountBusy] = useState(false);
  const [accountError, setAccountError] = useState<string | null>(null);
  const [accountNotice, setAccountNotice] = useState<string | null>(null);
  const [fingerprint, setFingerprint] = useState<FingerprintCheck | null>(null);
  const [newBank, setNewBank] = useState("tbank");
  const [newCustomBank, setNewCustomBank] = useState("");
  const [newCardNumber, setNewCardNumber] = useState("");
  const [newRecipient, setNewRecipient] = useState("");

  const [obsStatus, setObsStatus] = useState<ObsStatus | null>(null);
  const [showObsToken, setShowObsToken] = useState(false);
  const [obsNotice, setObsNotice] = useState<string | null>(null);
  const [obsError, setObsError] = useState<string | null>(null);
  const [queueState, setQueueState] = useState<AlertQueueState | null>(null);
  const [donations, setDonations] = useState<StoredDonation[]>([]);
  const [obsBusy, setObsBusy] = useState(false);
  const [testDonor, setTestDonor] = useState("TestViewer");
  const [testAmountRub, setTestAmountRub] = useState("500");
  const [testBank, setTestBank] = useState("tbank");
  const [testMessage, setTestMessage] = useState("Тестовый донат в OBS!");

  const [banksDash, setBanksDash] = useState<BanksDashboardState | null>(null);
  const [banksBusy, setBanksBusy] = useState(false);
  const [banksError, setBanksError] = useState<string | null>(null);
  const [banksNotice, setBanksNotice] = useState<string | null>(null);
  const [customBankUrl, setCustomBankUrl] = useState("");
  const [minStreamRub, setMinStreamRub] = useState("50");
  const [maxStreamRub, setMaxStreamRub] = useState("50000");

  async function refreshBanksState() {
    try {
      const next = await invoke<BanksDashboardState>("banks_get_status");
      setBanksDash(next);
      setMinStreamRub(String(Math.round(next.filter.min_amount_minor / 100)));
      setMaxStreamRub(String(Math.round(next.filter.max_amount_minor / 100)));
    } catch (err) {
      setBanksError(String(err));
    }
  }

  async function refreshObsData() {
    try {
      const [status, queue, list] = await Promise.all([
        invoke<ObsStatus>("obs_status"),
        invoke<AlertQueueState>("alert_queue_status"),
        invoke<StoredDonation[]>("donations_list", { limit: 50 }),
      ]);
      setObsStatus(status);
      setQueueState(queue);
      setDonations(list);
    } catch (err) {
      setObsError(String(err));
    }
  }

  async function refreshAccount() {
    try {
      const next = await invoke<AccountState>("auth_get_status");
      setAccount(next);
    } catch (err) {
      setAccountError(String(err));
    }
  }

  useEffect(() => {
    invoke<AppInfo>("get_app_info")
      .then(setAppInfo)
      .catch(() => setAppInfo({ name: "DiDonate", version: "0.1.0", mode: "Preview", api_base_url: "" }));

    invoke<BankItem[]>("get_supported_banks")
      .then((list) => {
        setBanks(list);
        if (list.length > 0) {
          setBankCode(list[0].code);
          setNewBank(list[0].code);
          setTestBank(list[0].code);
        }
      })
      .catch(() => undefined);

    void refreshAccount();
    const timer = window.setInterval(() => {
      void refreshAccount();
    }, 3000);
    return () => window.clearInterval(timer);
  }, []);

  useEffect(() => {
    if (tab !== "obs") return;
    void refreshObsData();
    const timer = window.setInterval(() => {
      void refreshObsData();
    }, 1500);
    return () => window.clearInterval(timer);
  }, [tab]);

  useEffect(() => {
    if (tab !== "banks") return;
    void refreshBanksState();
    const timer = window.setInterval(() => {
      void refreshBanksState();
    }, 2500);
    return () => window.clearInterval(timer);
  }, [tab]);

  useEffect(() => {
    invoke<FormattedComment>("format_donation_comment", {
      nickname: nick || null,
      message: msg || null,
      bankCode,
    })
      .then((res) => {
        setFormatted(res);
        return invoke<ParsedComment>("parse_donation_comment", { rawComment: res.text });
      })
      .then(setParsed)
      .catch(() => undefined);
  }, [bankCode, nick, msg]);

  async function handleValidateCard() {
    try {
      const res = await invoke<{ masked: string; payment_system: string }>("validate_card_number", {
        raw: cardInput,
      });
      setCardStatus(`Валидно (${res.payment_system}): ${res.masked}`);
    } catch (err) {
      setCardStatus(`Ошибка: ${String(err)}`);
    }
  }

  async function runAccountAction(action: () => Promise<AccountState>, successMessage?: string) {
    setAccountBusy(true);
    setAccountError(null);
    setAccountNotice(null);
    try {
      const next = await action();
      setAccount(next);
      if (successMessage) setAccountNotice(successMessage);
    } catch (err) {
      setAccountError(String(err));
      await refreshAccount();
    } finally {
      setAccountBusy(false);
    }
  }

  function handleLogin() {
    void runAccountAction(
      () => invoke<AccountState>("auth_start_twitch"),
      "Вход выполнен, профиль и карты синхронизированы."
    );
  }

  function handleLogout() {
    if (!window.confirm("Выйти из аккаунта? Карты в режиме «Только в приложении» останутся на этом ПК.")) {
      return;
    }
    setFingerprint(null);
    void runAccountAction(() => invoke<AccountState>("auth_logout"), "Вы вышли из аккаунта.");
  }

  function handleSync() {
    void runAccountAction(
      () => invoke<AccountState>("sync_profile_from_server"),
      "Профиль синхронизирован с сервером."
    );
  }

  async function handleVerifyFingerprint() {
    setAccountBusy(true);
    setAccountError(null);
    setAccountNotice(null);
    try {
      const res = await invoke<FingerprintCheck>("verify_cards_fingerprint");
      setFingerprint(res);
      if (res.matches) {
        setAccountNotice("Отпечаток карт совпадает.");
      } else {
        setAccountError(res.warning ?? "Отпечаток карт не совпадает.");
      }
    } catch (err) {
      setAccountError(String(err));
    } finally {
      setAccountBusy(false);
      await refreshAccount();
    }
  }

  function handleSwitchToAppOnly() {
    if (
      !window.confirm(
        "Переключить хранение карт в режим «Только в приложении»? " +
          "Сервер удалит сохранённые карты после подтверждения снимка из приложения. " +
          "Не закрывайте приложение до завершения операции."
      )
    ) {
      return;
    }
    void runAccountAction(
      () => invoke<AccountState>("switch_to_app_only"),
      "Карты перенесены в локальное зашифрованное хранилище, на сервере они удалены."
    );
  }

  function handleImportToServer() {
    if (
      !window.confirm(
        "Перенести карты из приложения на сервер? После этого карты будут храниться в базе сервера " +
          "в режиме «На сервере»."
      )
    ) {
      return;
    }
    void runAccountAction(
      () => invoke<AccountState>("import_cards_to_server"),
      "Карты перенесены на сервер, режим изменён на «На сервере»."
    );
  }

  function handlePublishToggle(enabled: boolean) {
    void runAccountAction(() => invoke<AccountState>("set_publish_enabled", { enabled }));
  }

  async function handleAddLocalCard() {
    if (!newCardNumber.trim()) {
      setAccountError("Введите номер карты.");
      return;
    }
    if (newBank === "custom" && !newCustomBank.trim()) {
      setAccountError("Укажите название банка для варианта «Другой банк».");
      return;
    }
    await runAccountAction(
      () =>
        invoke<AccountState>("create_local_card", {
          input: {
            bank_code: newBank,
            custom_bank_name: newBank === "custom" ? newCustomBank.trim() : null,
            card_number: newCardNumber,
            recipient_name: newRecipient.trim() || null,
          },
        }),
      "Карта добавлена в локальное хранилище."
    );
    setNewCardNumber("");
    setNewRecipient("");
    setNewCustomBank("");
  }

  function handleToggleCard(card: LocalCard) {
    void runAccountAction(() =>
      invoke<AccountState>("set_local_card_enabled", { id: card.id, enabled: !card.is_enabled })
    );
  }

  function handleDeleteCard(card: LocalCard) {
    if (!window.confirm("Удалить карту из локального хранилища?")) return;
    void runAccountAction(
      () => invoke<AccountState>("delete_local_card", { id: card.id }),
      "Карта удалена."
    );
  }

  function bankLabel(code: string, customName: string | null): string {
    if (code === "custom" && customName) return customName;
    const found = banks.find((bank) => bank.code === code);
    return found ? found.name : code;
  }

  async function handleCopyObsUrl() {
    if (!obsStatus?.url) return;
    setObsError(null);
    setObsNotice(null);
    try {
      await navigator.clipboard.writeText(obsStatus.url);
      setObsNotice("URL для OBS Browser Source скопирован в буфер обмена.");
    } catch (err) {
      setObsError(`Не удалось скопировать URL: ${String(err)}`);
    }
  }

  async function handleQueueAction(
    action: { type: "skip" | "pause" | "resume" | "clear" } | { type: "retry"; id: string }
  ) {
    setObsBusy(true);
    setObsError(null);
    setObsNotice(null);
    try {
      await invoke("alert_queue_action", { action });
      await refreshObsData();
    } catch (err) {
      setObsError(String(err));
    } finally {
      setObsBusy(false);
    }
  }

  async function handleSendTestDonation() {
    const parsedRub = Number(testAmountRub.replace(",", ".").trim());
    if (!Number.isFinite(parsedRub) || parsedRub <= 0) {
      setObsError("Укажите корректную сумму больше 0 ₽.");
      return;
    }
    const amountMinor = Math.round(parsedRub * 100);
    setObsBusy(true);
    setObsError(null);
    setObsNotice(null);
    try {
      await invoke<StoredDonation>("alert_test_donation", {
        input: {
          donor_name: testDonor.trim() || null,
          amount_minor: amountMinor,
          currency: "RUB",
          message: testMessage.trim() || null,
          bank_code: testBank,
        },
      });
      setObsNotice("Тестовый донат добавлен в очередь алертов и сохранён в историю.");
      await refreshObsData();
    } catch (err) {
      setObsError(String(err));
    } finally {
      setObsBusy(false);
    }
  }

  async function handleReplayDonation(donationId: string) {
    setObsBusy(true);
    setObsError(null);
    setObsNotice(null);
    try {
      await invoke("alert_replay_donation", { donationId });
      setObsNotice("Донат поставлен в очередь на повторный показ в OBS.");
      await refreshObsData();
    } catch (err) {
      setObsError(String(err));
    } finally {
      setObsBusy(false);
    }
  }

  async function runBankAction(action: () => Promise<BanksDashboardState>, notice?: string) {
    setBanksBusy(true);
    setBanksError(null);
    setBanksNotice(null);
    try {
      const next = await action();
      setBanksDash(next);
      if (notice) setBanksNotice(notice);
    } catch (err) {
      setBanksError(String(err));
    } finally {
      setBanksBusy(false);
    }
  }

  function handleSaveFilter(override?: Partial<BankFilterSettings>) {
    const current = banksDash?.filter ?? {
      mode: "strict" as const,
      min_amount_minor: 5000,
      max_amount_minor: 5000000,
      monitoring_paused: false,
    };
    const minRub = Math.max(1, Number(minStreamRub) || 50);
    const maxRub = Math.max(minRub, Number(maxStreamRub) || 50000);
    const nextFilter: BankFilterSettings = {
      mode: override?.mode ?? current.mode,
      min_amount_minor: override?.min_amount_minor ?? Math.round(minRub * 100),
      max_amount_minor: override?.max_amount_minor ?? Math.round(maxRub * 100),
      monitoring_paused: override?.monitoring_paused ?? current.monitoring_paused,
    };
    void runBankAction(
      () => invoke<BanksDashboardState>("bank_set_filter", { filter: nextFilter }),
      "Настройки мониторинга банков сохранены."
    );
  }

  const mode =
    account?.storage_mode?.card_storage_mode ?? account?.profile?.user.card_storage_mode ?? null;
  const modeLabel =
    mode === "server" ? "На сервере" : mode === "app_only" ? "Только в приложении" : "Не выбран";
  const relayConnected = account?.relay.connected ?? false;
  const serverCardsCount = account?.storage_mode?.payment_methods_count;
  const serverMismatch =
    mode === "server" &&
    serverCardsCount !== undefined &&
    serverCardsCount !== (account?.cards.length ?? 0);

  return (
    <div className="layout">
      <aside className="sidebar">
        <div className="brand">DiDonate</div>
        <div className="sub">
          {appInfo ? `v${appInfo.version} · ${appInfo.mode}` : "Rust Desktop Client"}
        </div>

        <button
          className={`nav-btn ${tab === "account" ? "active" : ""}`}
          onClick={() => setTab("account")}
        >
          Аккаунт и карты
        </button>
        <button className={`nav-btn ${tab === "core" ? "active" : ""}`} onClick={() => setTab("core")}>
          Ядро и проверка
        </button>
        <button className={`nav-btn ${tab === "banks" ? "active" : ""}`} onClick={() => setTab("banks")}>
          Мониторинг банков
        </button>
        <button className={`nav-btn ${tab === "obs" ? "active" : ""}`} onClick={() => setTab("obs")}>
          OBS и Алерты
        </button>
        <button
          className={`nav-btn ${tab === "integrations" ? "active" : ""}`}
          onClick={() => setTab("integrations")}
        >
          DonationAlerts и API (Ф5)
        </button>
      </aside>

      <main className="content">
        {tab === "account" && (
          <>
            <div className="card">
              <span className="badge">Фаза 2 · Аккаунт, SQLCipher и relay</span>
              <h2 style={{ margin: "12px 0 6px" }}>Аккаунт и хранение карт</h2>
              <p style={{ margin: 0, color: "#94a3b8", fontSize: 14 }}>
                Вход через Twitch выполняется в системном браузере. Токен сессии и ключ локальной БД
                хранятся в Windows Credential Manager; карты в режиме «Только в приложении» лежат в
                зашифрованной SQLCipher базе на этом ПК.
              </p>
            </div>

            {accountError && <div className="msg-box error">{accountError}</div>}
            {accountNotice && <div className="msg-box ok">{accountNotice}</div>}

            <div className="card">
              <div className="row-between">
                <div>
                  <h3 className="section-title">Профиль</h3>
                  {account?.authenticated && account.profile ? (
                    <div className="muted">
                      Вы вошли как <strong>{account.profile.user.display_name}</strong> (@
                      {account.profile.user.twitch_login}) · слаг: {account.profile.user.slug}
                      <br />
                      Сессия действует до: {formatDate(account.session_expires_at)} · последняя
                      синхронизация: {formatDate(account.last_sync_at)}
                    </div>
                  ) : (
                    <div className="muted">
                      {account?.authenticated
                        ? "Сессия активна, профиль ещё не синхронизирован."
                        : "Вы не авторизованы. Нажмите «Войти через Twitch»."}
                    </div>
                  )}
                </div>
                <div className="row-actions">
                  {!account?.authenticated ? (
                    <button className="btn" disabled={accountBusy} onClick={handleLogin}>
                      {accountBusy ? "Ожидание входа…" : "Войти через Twitch"}
                    </button>
                  ) : (
                    <>
                      <button
                        className="btn"
                        disabled={accountBusy || account?.syncing}
                        onClick={handleSync}
                      >
                        {account?.syncing || accountBusy ? "Синхронизация…" : "Синхронизировать"}
                      </button>
                      <button
                        className="btn secondary"
                        disabled={accountBusy}
                        onClick={() => void invoke("open_site", { path: "/dashboard" })}
                      >
                        Личный кабинет
                      </button>
                      <button className="btn secondary" disabled={accountBusy} onClick={handleLogout}>
                        Выйти
                      </button>
                    </>
                  )}
                </div>
              </div>
              {account?.last_sync_error && (
                <div className="msg-box error" style={{ marginTop: 12, marginBottom: 0 }}>
                  Ошибка синхронизации: {account.last_sync_error}
                </div>
              )}
              {account?.cards_warning && (
                <div className="msg-box warn" style={{ marginTop: 12, marginBottom: 0 }}>
                  {account.cards_warning}
                </div>
              )}
              {serverMismatch && (
                <div className="msg-box warn" style={{ marginTop: 12, marginBottom: 0 }}>
                  Количество карт на сервере ({serverCardsCount}) отличается от локальной копии (
                  {account?.cards.length}). Нажмите «Синхронизировать» и проверьте список.
                </div>
              )}
            </div>

            {account?.authenticated && (
              <>
                <div className="card">
                  <div className="row-between">
                    <div>
                      <h3 className="section-title">Режим хранения карт и relay</h3>
                      <div className="muted">
                        Режим: <strong>{modeLabel}</strong> · карт на сервере:{" "}
                        {account.storage_mode?.payment_methods_count ?? "—"} · приложение:{" "}
                        <span className={relayConnected ? "status-on" : "status-off"}>
                          {relayConnected ? "онлайн" : "офлайн"}
                        </span>
                      </div>
                    </div>
                    <div className="row-actions">
                      {mode === null && (
                        <button
                          className="btn secondary"
                          disabled={accountBusy}
                          onClick={() => void invoke("open_site", { path: "/onboarding/storage" })}
                        >
                          Выбрать режим на сайте
                        </button>
                      )}
                      {mode === "server" && (
                        <button
                          className="btn"
                          disabled={accountBusy || account?.syncing}
                          onClick={handleSwitchToAppOnly}
                        >
                          Перенести карты в приложение
                        </button>
                      )}
                      {mode === "app_only" && (
                        <button
                          className="btn secondary"
                          disabled={accountBusy || account.syncing}
                          onClick={handleImportToServer}
                        >
                          Перенести карты на сервер
                        </button>
                      )}
                    </div>
                  </div>

                  {mode === "server" && (
                    <p className="hint">
                      Для переключения в режим «Только в приложении» приложение должно быть онлайн:
                      relay подтвердит серверу актуальный снимок карт, после чего сервер удалит свою
                      копию. Кнопка станет доступна после подтверждения снимка.
                    </p>
                  )}
                  {mode === "app_only" && (
                    <p className="hint">
                      В этом режиме карты редактируются только здесь. Пока приложение онлайн, оно
                      передаёт публичной странице актуальный снимок карт по relay; при закрытии
                      приложения страница станет офлайн в течение минуты.
                    </p>
                  )}

                  <div className="relay-grid">
                    <div>
                      <span className="muted">Relay:</span>{" "}
                      <strong>{relayConnected ? "подключён" : "нет соединения"}</strong>
                    </div>
                    <div>
                      <span className="muted">Опубликовано карт:</span>{" "}
                      <strong>{account.relay.published_cards}</strong>
                    </div>
                    <div>
                      <span className="muted">Последний ack снимка:</span>{" "}
                      {formatDate(account.relay.last_snapshot_ack_at)}
                    </div>
                    <div>
                      <span className="muted">Последний heartbeat:</span>{" "}
                      {formatDate(account.relay.last_heartbeat_ack_at)}
                    </div>
                    <div>
                      <span className="muted">Попыток переподключения:</span>{" "}
                      {account.relay.reconnect_attempts}
                    </div>
                    <div>
                      <span className="muted">Ошибка relay:</span>{" "}
                      {account.relay.last_error ?? "—"}
                    </div>
                  </div>

                  <label className="checkbox-row" style={{ marginTop: 12 }}>
                    <input
                      type="checkbox"
                      checked={account.publish_enabled}
                      disabled={accountBusy}
                      onChange={(e) => handlePublishToggle(e.target.checked)}
                    />
                    Публиковать карты через relay, пока приложение запущено
                  </label>
                </div>

                <div className="card">
                  <div className="row-between">
                    <h3 className="section-title">Карты</h3>
                    <div className="row-actions">
                      <button
                        className="btn small secondary"
                        disabled={accountBusy}
                        onClick={handleVerifyFingerprint}
                      >
                        Проверить отпечаток
                      </button>
                    </div>
                  </div>

                  {fingerprint && (
                    <div
                      className={`msg-box ${fingerprint.matches ? "ok" : "warn"}`}
                      style={{ marginTop: 0 }}
                    >
                      Отпечаток локальной копии: <code>{fingerprint.local_fingerprint}</code>
                      {fingerprint.remote_fingerprint && (
                        <>
                          <br />
                          Отпечаток сервера: <code>{fingerprint.remote_fingerprint}</code>
                        </>
                      )}
                      <br />
                      {fingerprint.matches ? "Совпадает." : fingerprint.warning ?? "Не совпадает."}
                    </div>
                  )}

                  {account.cards.length === 0 ? (
                    <div className="muted">Карт пока нет.</div>
                  ) : (
                    <div className="list">
                      {account.cards.map((card) => (
                        <div className="list-item" key={card.id}>
                          <div>
                            <strong>{bankLabel(card.bank_code, card.custom_bank_name)}</strong>
                            <div className="muted">
                              {maskCard(card.card_number)}
                              {card.recipient_name ? ` · ${card.recipient_name}` : ""}
                            </div>
                          </div>
                          <div className="row-actions">
                            <span className={`pill ${card.is_enabled ? "on" : "off"}`}>
                              {card.is_enabled ? "Включена" : "Отключена"}
                            </span>
                            {mode === "app_only" && (
                              <>
                                <button
                                  className="btn small secondary"
                                  disabled={accountBusy}
                                  onClick={() => handleToggleCard(card)}
                                >
                                  {card.is_enabled ? "Отключить" : "Включить"}
                                </button>
                                <button
                                  className="btn small danger"
                                  disabled={accountBusy}
                                  onClick={() => handleDeleteCard(card)}
                                >
                                  Удалить
                                </button>
                              </>
                            )}
                          </div>
                        </div>
                      ))}
                    </div>
                  )}

                  {mode === "server" && (
                    <p className="hint">
                      Карты хранятся на сервере. Добавляйте и изменяйте их в личном кабинете на сайте —
                      приложение подтянет изменения при синхронизации.
                    </p>
                  )}

                  {mode === "app_only" && (
                    <div className="add-card">
                      <h4 className="section-title small">Добавить карту</h4>
                      <div className="grid-2">
                        <div>
                          <label>Банк</label>
                          <select value={newBank} onChange={(e) => setNewBank(e.target.value)}>
                            {banks.map((bank) => (
                              <option key={bank.code} value={bank.code}>
                                {bank.name}
                              </option>
                            ))}
                          </select>
                        </div>
                        <div>
                          <label>Получатель (необязательно)</label>
                          <input
                            value={newRecipient}
                            onChange={(e) => setNewRecipient(e.target.value)}
                            placeholder="Имя на карте"
                          />
                        </div>
                      </div>
                      {newBank === "custom" && (
                        <div style={{ marginTop: 12 }}>
                          <label>Название банка</label>
                          <input
                            value={newCustomBank}
                            onChange={(e) => setNewCustomBank(e.target.value)}
                            placeholder="Например, Райффайзен"
                          />
                        </div>
                      )}
                      <div style={{ marginTop: 12 }}>
                        <label>Номер карты (проверяется локально по алгоритму Луна)</label>
                        <div className="row">
                          <input
                            value={newCardNumber}
                            onChange={(e) => setNewCardNumber(e.target.value)}
                            placeholder="0000 0000 0000 0000"
                          />
                          <button
                            className="btn"
                            disabled={accountBusy}
                            onClick={() => void handleAddLocalCard()}
                          >
                            Добавить
                          </button>
                        </div>
                      </div>
                    </div>
                  )}
                </div>
              </>
            )}

            {!account?.authenticated && (
              <div className="card">
                <h3 className="section-title">Как это работает</h3>
                <p className="muted" style={{ marginBottom: 0 }}>
                  1. Войдите через Twitch — откроется браузер, после подтверждения приложение получит
                  одноразовый код и обменяет его на desktop-сессию.
                  <br />
                  2. Выберите режим хранения карт на сайте: «На сервере» или «Только в приложении».
                  <br />
                  3. Синхронизируйте профиль и карты; приложение установит relay-соединение для
                  публичной страницы.
                </p>
              </div>
            )}
          </>
        )}

        {tab === "core" && (
          <>
            <div className="card">
              <span className="badge">Фаза 0 · Zero-Knowledge Local Core</span>
              <h2 style={{ margin: "12px 0 6px" }}>Живая проверка Rust-ядра (donate-core)</h2>
              <p style={{ margin: 0, color: "#94a3b8", fontSize: 14 }}>
                Данные обрабатываются локально через Tauri IPC без отправки на сервер.
              </p>
            </div>

            <div className="card">
              <div className="grid-2" style={{ marginBottom: 12 }}>
                <div>
                  <label>Банк</label>
                  <select value={bankCode} onChange={(e) => setBankCode(e.target.value)}>
                    {banks.map((b) => (
                      <option key={b.code} value={b.code}>
                        {b.name} (до {b.max_comment_length} симв.)
                      </option>
                    ))}
                  </select>
                </div>
                <div>
                  <label>Никнейм донатера</label>
                  <input value={nick} onChange={(e) => setNick(e.target.value)} />
                </div>
              </div>

              <div style={{ marginBottom: 12 }}>
                <label>Сообщение</label>
                <input value={msg} onChange={(e) => setMsg(e.target.value)} />
              </div>

              {formatted && (
                <>
                  <label>
                    Собранный комментарий ({formatted.char_count}/{formatted.max_chars})
                  </label>
                  <div className="mono">{formatted.text}</div>
                </>
              )}

              {parsed && (
                <div style={{ marginTop: 12, fontSize: 13, color: "#cbd5e1" }}>
                  Распознано парсером: <strong>{parsed.donor_name ?? "Аноним"}</strong> —{" "}
                  <span>{parsed.message ?? "(без текста)"}</span>
                </div>
              )}
            </div>

            <div className="card">
              <label>Проверка номера карты по алгоритму Луна</label>
              <div style={{ display: "flex", gap: 10 }}>
                <input value={cardInput} onChange={(e) => setCardInput(e.target.value)} />
                <button className="btn" onClick={handleValidateCard}>
                  Проверить
                </button>
              </div>
              {cardStatus && <p style={{ margin: "10px 0 0", fontSize: 13 }}>{cardStatus}</p>}
            </div>
          </>
        )}

        {tab === "obs" && (
          <>
            <div className="card">
              <span className="badge">Фаза 2 · Локальный OBS-сервер и алерты</span>
              <h2 style={{ margin: "12px 0 6px" }}>OBS Browser Source и очередь алертов</h2>
              <p style={{ margin: 0, color: "#94a3b8", fontSize: 14 }}>
                Встроенный сервер работает локально на 127.0.0.1:39110 с 256-bit токеном из Windows
                Credential Manager и защитой от DNS Rebinding.
              </p>
            </div>

            {obsError && <div className="msg-box error">{obsError}</div>}
            {obsNotice && <div className="msg-box ok">{obsNotice}</div>}

            <div className="card">
              <div className="row-between">
                <div>
                  <h3 className="section-title">Локальный OBS-сервер</h3>
                  <div className="muted">
                    Статус:{" "}
                    {obsStatus?.url ? (
                      <span className="status-on">Запущен (127.0.0.1:39110)</span>
                    ) : (
                      <span className="status-off">Ошибка запуска</span>
                    )}
                  </div>
                </div>
                <div className="row-actions">
                  {obsStatus?.url && (
                    <>
                      <button
                        className="btn secondary small"
                        onClick={() => setShowObsToken((prev) => !prev)}
                      >
                        {showObsToken ? "Скрыть токен" : "Показать токен"}
                      </button>
                      <button className="btn small" onClick={() => void handleCopyObsUrl()}>
                        Скопировать URL
                      </button>
                    </>
                  )}
                </div>
              </div>
              {obsStatus?.error && (
                <div className="msg-box error" style={{ marginTop: 12, marginBottom: 0 }}>
                  {obsStatus.error}
                </div>
              )}
              {obsStatus?.url && (
                <>
                  <div className="mono" style={{ marginTop: 12 }}>
                    {showObsToken ? obsStatus.url : maskObsUrl(obsStatus.url)}
                  </div>
                  <p className="hint">
                    В OBS Studio добавьте источник «Браузер» (Browser Source), вставьте скопированный
                    URL, рекомендуемый размер 800×400. Токен не показывайте на стриме.
                  </p>
                </>
              )}
            </div>

            <div className="card">
              <div className="row-between">
                <div>
                  <h3 className="section-title">Очередь алертов</h3>
                  <div className="muted">
                    Состояние:{" "}
                    {queueState?.paused ? (
                      <span className="status-off">На паузе</span>
                    ) : (
                      <span className="status-on">Активна</span>
                    )}{" "}
                    · в очереди: {queueState?.pending.length ?? 0} · длительность показа:{" "}
                    {((queueState?.duration_ms ?? 8000) / 1000).toFixed(0)} с
                  </div>
                </div>
                <div className="row-actions">
                  {queueState?.paused ? (
                    <button
                      className="btn small"
                      disabled={obsBusy}
                      onClick={() => void handleQueueAction({ type: "resume" })}
                    >
                      Возобновить
                    </button>
                  ) : (
                    <button
                      className="btn secondary small"
                      disabled={obsBusy}
                      onClick={() => void handleQueueAction({ type: "pause" })}
                    >
                      Пауза
                    </button>
                  )}
                  <button
                    className="btn secondary small"
                    disabled={obsBusy || !queueState?.current}
                    onClick={() => void handleQueueAction({ type: "skip" })}
                  >
                    Пропустить
                  </button>
                  <button
                    className="btn secondary small"
                    disabled={obsBusy || !queueState?.current}
                    onClick={() =>
                      queueState?.current &&
                      void handleQueueAction({ type: "retry", id: queueState.current.id })
                    }
                  >
                    Повторить текущий
                  </button>
                  <button
                    className="btn danger small"
                    disabled={obsBusy || (queueState?.pending.length ?? 0) === 0}
                    onClick={() => void handleQueueAction({ type: "clear" })}
                  >
                    Очистить очередь
                  </button>
                </div>
              </div>

              {queueState?.current ? (
                <div className="list-item" style={{ marginTop: 12 }}>
                  <div>
                    <strong>
                      Сейчас на экране: {queueState.current.donation.donor_name ?? "Аноним"} —{" "}
                      {formatMinorAmount(
                        queueState.current.donation.amount_minor,
                        queueState.current.donation.currency
                      )}
                    </strong>
                    <div className="muted">
                      {queueState.current.donation.message || "(без сообщения)"}
                    </div>
                  </div>
                  <span className="pill on">Показывается</span>
                </div>
              ) : (
                <p className="hint">Сейчас активный алерт не воспроизводится.</p>
              )}
            </div>

            <div className="card">
              <h3 className="section-title">Тестовый донат</h3>
              <div className="grid-2" style={{ marginBottom: 12 }}>
                <div>
                  <label>Никнейм донатера</label>
                  <input
                    value={testDonor}
                    onChange={(e) => setTestDonor(e.target.value)}
                    placeholder="Аноним"
                  />
                </div>
                <div>
                  <label>Сумма (₽)</label>
                  <input
                    value={testAmountRub}
                    onChange={(e) => setTestAmountRub(e.target.value)}
                    placeholder="500"
                  />
                </div>
              </div>
              <div className="grid-2" style={{ marginBottom: 12 }}>
                <div>
                  <label>Банк</label>
                  <select value={testBank} onChange={(e) => setTestBank(e.target.value)}>
                    {banks.map((b) => (
                      <option key={b.code} value={b.code}>
                        {b.name}
                      </option>
                    ))}
                  </select>
                </div>
                <div>
                  <label>Сообщение</label>
                  <input
                    value={testMessage}
                    onChange={(e) => setTestMessage(e.target.value)}
                    placeholder="Текст доната"
                  />
                </div>
              </div>
              <button
                className="btn"
                disabled={obsBusy}
                onClick={() => void handleSendTestDonation()}
              >
                Отправить тестовый донат
              </button>
            </div>

            <div className="card">
              <div className="row-between">
                <h3 className="section-title">История донатов ({donations.length})</h3>
                <button
                  className="btn secondary small"
                  disabled={obsBusy}
                  onClick={() => void refreshObsData()}
                >
                  Обновить
                </button>
              </div>
              {donations.length === 0 ? (
                <p className="muted" style={{ marginBottom: 0 }}>
                  История донатов пуста. Отправьте тестовый донат, чтобы проверить запись в
                  зашифрованную БД и отображение в OBS.
                </p>
              ) : (
                <div className="list">
                  {donations.map((don) => (
                    <div className="list-item" key={don.id}>
                      <div>
                        <div>
                          <strong>{don.donor_name ?? "Аноним"}</strong> ·{" "}
                          <strong>{formatMinorAmount(don.amount_minor, don.currency)}</strong> ·{" "}
                          <span className="muted">{bankLabel(don.bank_code, null)}</span>
                        </div>
                        <div className="muted">
                          {don.message || "(без сообщения)"} · {formatDate(don.received_at)}
                        </div>
                      </div>
                      <div className="row-actions">
                        {don.is_test && <span className="pill off">Тест</span>}
                        <span className={`pill ${don.alert_status === "shown" ? "on" : "off"}`}>
                          {alertStatusLabel(don.alert_status)}
                        </span>
                        <button
                          className="btn secondary small"
                          disabled={obsBusy}
                          onClick={() => void handleReplayDonation(don.id)}
                        >
                          Повторить
                        </button>
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </div>
          </>
        )}

        {tab === "banks" && (
          <>
            <div className="card">
              <span className="badge">Фаза 3 · Stream-Safe WebView2 и адаптеры банков</span>
              <h2 style={{ margin: "12px 0 6px" }}>Изолированный мониторинг банков</h2>
              <p style={{ margin: 0, color: "#94a3b8", fontSize: 14 }}>
                Каждый банк открывается в отдельном профиле WebView2 со строгим Allowlist доменов,
                блокировкой захвата экрана (WDA_EXCLUDEFROMCAPTURE) и CSS-блюром балансов.
              </p>
            </div>

            {banksError && <div className="msg-box error">{banksError}</div>}
            {banksNotice && <div className="msg-box ok">{banksNotice}</div>}

            <div className="card">
              <div className="row-between">
                <div>
                  <h3 className="section-title">Режим распознавания переводов</h3>
                  <div className="muted">
                    Статус:{" "}
                    {banksDash?.filter.monitoring_paused ? (
                      <span className="status-off">На паузе</span>
                    ) : (
                      <span className="status-on">Активен</span>
                    )}
                  </div>
                </div>
                <div className="row-actions">
                  <button
                    className="btn secondary small"
                    disabled={banksBusy}
                    onClick={() =>
                      handleSaveFilter({
                        monitoring_paused: !(banksDash?.filter.monitoring_paused ?? false),
                      })
                    }
                  >
                    {banksDash?.filter.monitoring_paused
                      ? "Возобновить мониторинг"
                      : "Пауза мониторинга"}
                  </button>
                </div>
              </div>

              <div className="grid-2" style={{ marginTop: 12 }}>
                <div>
                  <label>Режим фильтрации</label>
                  <select
                    value={banksDash?.filter.mode ?? "strict"}
                    onChange={(e) =>
                      handleSaveFilter({
                        mode: e.target.value as "strict" | "stream_mode",
                      })
                    }
                  >
                    <option value="strict">Строгий (только с маркером доната)</option>
                    <option value="stream_mode">
                      Стрим-режим (плюс переводы без комментария в диапазоне)
                    </option>
                  </select>
                </div>
                <div className="grid-2">
                  <div>
                    <label>Мин. сумма (₽)</label>
                    <input
                      value={minStreamRub}
                      onChange={(e) => setMinStreamRub(e.target.value)}
                      disabled={banksDash?.filter.mode !== "stream_mode"}
                    />
                  </div>
                  <div>
                    <label>Макс. сумма (₽)</label>
                    <input
                      value={maxStreamRub}
                      onChange={(e) => setMaxStreamRub(e.target.value)}
                      disabled={banksDash?.filter.mode !== "stream_mode"}
                    />
                  </div>
                </div>
              </div>
              {banksDash?.filter.mode === "stream_mode" && (
                <div style={{ marginTop: 12 }}>
                  <button
                    className="btn small"
                    disabled={banksBusy}
                    onClick={() => handleSaveFilter()}
                  >
                    Применить диапазон
                  </button>
                </div>
              )}
            </div>

            <div className="card">
              <h3 className="section-title">Банки и изолированные сессии</h3>
              <div className="list">
                {(banksDash?.banks ?? []).map((bank) => (
                  <div className="list-item" key={bank.bank_code} style={{ alignItems: "flex-start" }}>
                    <div style={{ flex: 1 }}>
                      <div className="row" style={{ flexWrap: "wrap" }}>
                        <strong>{bank.name}</strong>
                        <span className="pill off">v{bank.adapter_version}</span>
                        <span
                          className={`pill ${
                            bank.state === "monitoring"
                              ? "on"
                              : bank.state === "session_expired"
                                ? "off"
                                : "off"
                          }`}
                        >
                          {bankSessionLabel(bank.state)}
                        </span>
                        {bank.window_open && (
                          <span className={`pill ${bank.stream_safe.applied ? "on" : "off"}`}>
                            {bank.stream_safe.applied
                              ? "Stream-Safe: WDA активен"
                              : `Stream-Safe: ${bank.stream_safe.mode}`}
                          </span>
                        )}
                      </div>
                      <div className="muted" style={{ marginTop: 4 }}>
                        Просмотрено операций (baseline + донаты): {bank.seen_count} · последнее
                        событие: {formatDate(bank.last_event_at)}
                      </div>
                      {bank.stream_safe.warning && (
                        <div className="msg-box warn" style={{ marginTop: 8, marginBottom: 0 }}>
                          {bank.stream_safe.warning}
                        </div>
                      )}
                      {bank.last_error && (
                        <div className="msg-box error" style={{ marginTop: 8, marginBottom: 0 }}>
                          {bank.last_error}
                        </div>
                      )}
                      {bank.bank_code === "custom" && (
                        <div style={{ marginTop: 8 }}>
                          <input
                            value={customBankUrl || bank.custom_url || ""}
                            onChange={(e) => setCustomBankUrl(e.target.value)}
                            placeholder="https://online.yourbank.ru/"
                          />
                        </div>
                      )}
                    </div>
                    <div className="row-actions">
                      <button
                        className="btn small"
                        disabled={banksBusy}
                        onClick={() =>
                          void runBankAction(
                            () =>
                              invoke<BanksDashboardState>("bank_open", {
                                bankCode: bank.bank_code,
                                customUrl:
                                  bank.bank_code === "custom"
                                    ? (customBankUrl || bank.custom_url || "").trim() || null
                                    : null,
                              }),
                            `Окно ${bank.name} открыто в защищённом режиме.`
                          )
                        }
                      >
                        {bank.window_open ? "Показать" : "Открыть"}
                      </button>
                      {bank.window_open && (
                        <>
                          <button
                            className="btn secondary small"
                            disabled={banksBusy}
                            onClick={() =>
                              void runBankAction(() =>
                                invoke<BanksDashboardState>("bank_toggle_visibility", {
                                  bankCode: bank.bank_code,
                                })
                              )
                            }
                          >
                            {bank.window_visible ? "Скрыть для стрима" : "Показать окно"}
                          </button>
                          <button
                            className="btn secondary small"
                            disabled={banksBusy}
                            onClick={() =>
                              void runBankAction(() =>
                                invoke<BanksDashboardState>("bank_toggle_blur", {
                                  bankCode: bank.bank_code,
                                  enabled: !bank.blur_enabled,
                                })
                              )
                            }
                          >
                            {bank.blur_enabled ? "Выкл. блюр" : "Вкл. блюр"}
                          </button>
                          {bank.state !== "monitoring" && (
                            <button
                              className="btn secondary small"
                              disabled={banksBusy}
                              onClick={() =>
                                void runBankAction(
                                  () =>
                                    invoke<BanksDashboardState>("bank_complete_baseline", {
                                      bankCode: bank.bank_code,
                                    }),
                                  `Мониторинг ${bank.name} переведён в активный режим.`
                                )
                              }
                            >
                              Завершить Baseline
                            </button>
                          )}
                          <button
                            className="btn danger small"
                            disabled={banksBusy}
                            onClick={() => {
                              if (
                                !window.confirm(
                                  `Закрыть ${bank.name} и очистить изолированный профиль WebView2?`
                                )
                              ) {
                                return;
                              }
                              void runBankAction(
                                () =>
                                  invoke<BanksDashboardState>("bank_close_and_clear", {
                                    bankCode: bank.bank_code,
                                    clearProfile: true,
                                  }),
                                `Профиль ${bank.name} закрыт и очищен.`
                              );
                            }}
                          >
                            Очистить профиль
                          </button>
                        </>
                      )}
                    </div>
                  </div>
                ))}
              </div>
            </div>
          </>
        )}

        {tab !== "account" && tab !== "core" && tab !== "obs" && tab !== "banks" && (
          <div className="card">
            <h2 style={{ marginTop: 0 }}>Раздел в дорожной карте</h2>
            <p style={{ color: "#94a3b8" }}>
              Этот модуль запланирован по ROADMAP.md (Фазы 2–5): локальная БД SQLCipher, OBS-сервер,
              изолированный WebView2 мониторинг банков (Т-Банк, Сбербанк, Альфа-Банк) и мост DonationAlerts.
            </p>
          </div>
        )}
      </main>
    </div>
  );
}
