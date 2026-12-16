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
  min_amount_hint: number | null;
  preset_amounts_json: unknown;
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
          Мониторинг банков (Ф3)
        </button>
        <button className={`nav-btn ${tab === "obs" ? "active" : ""}`} onClick={() => setTab("obs")}>
          OBS-виджеты и TTS (Ф2/Ф4)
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

        {tab !== "account" && tab !== "core" && (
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
