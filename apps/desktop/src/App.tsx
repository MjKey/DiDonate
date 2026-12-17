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

type Tab = "account" | "core" | "banks" | "obs" | "integrations" | "security";

interface NetworkAuditEntry {
  timestamp: string;
  host: string;
  category: string;
  allowed: boolean;
}

interface ObsStatus {
  url: string | null;
  alert_url: string | null;
  goal_url: string | null;
  stats_url: string | null;
  ticker_url: string | null;
  api_base_url: string | null;
  error: string | null;
}

interface ForwardDeliveryRecord {
  id: string;
  donation_id: string;
  integration_id: string;
  status: string;
  attempts: number;
  last_error: string | null;
  next_retry_at: string | null;
  delivered_at: string | null;
}

interface IntegrationsDashboardState {
  donationalerts: {
    enabled: boolean;
    has_token: boolean;
    config: {
      api_base_url: string;
      header_template: string;
      image_url: string | null;
      sound_url: string | null;
    };
  };
  webhook: {
    enabled: boolean;
    has_secret: boolean;
    url: string;
  };
  twitch_chat: {
    enabled: boolean;
    has_token: boolean;
    config: {
      client_id: string;
      broadcaster_id: string;
      sender_id: string;
      template: string;
    };
  };
  deliveries: ForwardDeliveryRecord[];
}

type ObsSubTab = "queue" | "variations" | "goals" | "tts_mod";

interface AlertVariationConfig {
  name: string;
  layout: string;
  bg_color: string;
  accent_color: string;
  text_color: string;
  font_family: string;
  animation: string;
  duration_ms: number;
  volume: number;
  image_file: string | null;
  sound_file: string | null;
  custom_html: string | null;
}

interface AlertVariationCondition {
  exact_amount_minor: number | null;
  min_amount_minor: number | null;
  max_amount_minor: number | null;
  bank_code: string | null;
}

interface AlertVariationDto {
  id: string;
  priority: number;
  condition_type: string;
  condition: AlertVariationCondition;
  config: AlertVariationConfig;
  is_enabled: boolean;
}

interface DonationGoalRecord {
  id: string;
  title: string;
  target_minor: number;
  current_minor: number;
  manual_offset_minor: number;
  currency: string;
  is_active: boolean;
}

interface TopDonor {
  donor_name: string;
  total_minor: number;
  count: number;
}

interface StatsSummary {
  last_donor: string | null;
  last_amount_minor: number | null;
  last_currency: string;
  total_amount_minor: number;
  donations_count: number;
  top_donors: TopDonor[];
}

interface MediaFileInfo {
  file_id: string;
  size_bytes: number;
  mime_type: string;
}

interface WidgetsDashboardState {
  variations: AlertVariationDto[];
  goals: DonationGoalRecord[];
  stats: StatsSummary;
  media: MediaFileInfo[];
}

interface TtsSettings {
  enabled: boolean;
  provider: "windows_sapi" | "local_onnx" | "byok_http";
  min_amount_minor: number;
  delay_ms: number;
  max_chars: number;
  voice: string;
  rate: number;
  volume: number;
  onnx_command: string;
  byok_url: string;
}

interface ModerationRuleRecord {
  id: string;
  rule_type: string;
  pattern: string;
  action: string;
  is_enabled: boolean;
}

interface ModerationState {
  config: { premoderation_enabled: boolean };
  rules: ModerationRuleRecord[];
  pending: StoredDonation[];
}

interface HotkeyBinding {
  action: string;
  shortcut: string;
  description: string;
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

  const [obsSubTab, setObsSubTab] = useState<ObsSubTab>("queue");
  const [widgetsDash, setWidgetsDash] = useState<WidgetsDashboardState | null>(null);
  const [ttsSettings, setTtsSettings] = useState<TtsSettings | null>(null);
  const [modState, setModState] = useState<ModerationState | null>(null);
  const [hotkeys, setHotkeys] = useState<HotkeyBinding[]>([]);

  const [varName, setVarName] = useState("Крупный донат");
  const [varCondType, setVarCondType] = useState("amount_range");
  const [varExactRub, setVarExactRub] = useState("666");
  const [varMinRub, setVarMinRub] = useState("1000");
  const [varMaxRub, setVarMaxRub] = useState("100000");
  const [varBank, setVarBank] = useState("tbank");
  const [varLayout, setVarLayout] = useState("above");
  const [varAnim, setVarAnim] = useState("bounce");
  const [varDurationSec, setVarDurationSec] = useState("8");
  const [varVolume, setVarVolume] = useState("80");
  const [varBgColor, setVarBgColor] = useState("rgba(15, 23, 42, 0.94)");
  const [varAccentColor, setVarAccentColor] = useState("#22d3ee");
  const [varImageFile, setVarImageFile] = useState("");
  const [varSoundFile, setVarSoundFile] = useState("");
  const [varCustomHtml, setVarCustomHtml] = useState("");

  const [goalTitle, setGoalTitle] = useState("На новый микрофон");
  const [goalTargetRub, setGoalTargetRub] = useState("15000");
  const [ruleType, setRuleType] = useState("stop_word");
  const [rulePattern, setRulePattern] = useState("");
  const [ruleAction, setRuleAction] = useState("mask");

  const [intgDash, setIntgDash] = useState<IntegrationsDashboardState | null>(null);
  const [intgBusy, setIntgBusy] = useState(false);
  const [intgError, setIntgError] = useState<string | null>(null);
  const [intgNotice, setIntgNotice] = useState<string | null>(null);
  const [daEnabled, setDaEnabled] = useState(false);
  const [daHeaderTpl, setDaHeaderTpl] = useState("{donor} — {amount} {currency}");
  const [daToken, setDaToken] = useState("");
  const [whEnabled, setWhEnabled] = useState(false);
  const [whUrl, setWhUrl] = useState("");
  const [whSecret, setWhSecret] = useState("");
  const [tcEnabled, setTcEnabled] = useState(false);
  const [tcClientId, setTcClientId] = useState("");
  const [tcBroadcasterId, setTcBroadcasterId] = useState("");
  const [tcSenderId, setTcSenderId] = useState("");
  const [tcTemplate, setTcTemplate] = useState(
    "Спасибо, {donor}, за поддержку на {amount} {currency}!"
  );
  const [tcToken, setTcToken] = useState("");
  const [netLog, setNetLog] = useState<NetworkAuditEntry[]>([]);
  const [secNotice, setSecNotice] = useState<string | null>(null);
  const [secError, setSecError] = useState<string | null>(null);

  async function refreshSecurityTab() {
    try {
      const [entries, status, bState] = await Promise.all([
        invoke<NetworkAuditEntry[]>("security_network_log"),
        invoke<ObsStatus>("obs_status"),
        invoke<BanksDashboardState>("banks_get_status"),
      ]);
      setNetLog(entries);
      setObsStatus(status);
      setBanksDash(bState);
    } catch (err) {
      setSecError(String(err));
    }
  }

  async function refreshIntegrations() {
    try {
      const [data, status] = await Promise.all([
        invoke<IntegrationsDashboardState>("integrations_get_state"),
        invoke<ObsStatus>("obs_status"),
      ]);
      setIntgDash(data);
      setObsStatus(status);
      setDaEnabled(data.donationalerts.enabled);
      setDaHeaderTpl(data.donationalerts.config.header_template);
      setWhEnabled(data.webhook.enabled);
      setWhUrl(data.webhook.url);
      setTcEnabled(data.twitch_chat.enabled);
      setTcClientId(data.twitch_chat.config.client_id);
      setTcBroadcasterId(data.twitch_chat.config.broadcaster_id);
      setTcSenderId(data.twitch_chat.config.sender_id);
      setTcTemplate(data.twitch_chat.config.template);
    } catch (err) {
      setIntgError(String(err));
    }
  }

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
      const [status, queue, list, wState, tts, mod, hk] = await Promise.all([
        invoke<ObsStatus>("obs_status"),
        invoke<AlertQueueState>("alert_queue_status"),
        invoke<StoredDonation[]>("donations_list", { limit: 50 }),
        invoke<WidgetsDashboardState>("widgets_get_state"),
        invoke<TtsSettings>("tts_get_settings"),
        invoke<ModerationState>("moderation_get_state"),
        invoke<HotkeyBinding[]>("hotkeys_get_bindings"),
      ]);
      setObsStatus(status);
      setQueueState(queue);
      setDonations(list);
      setWidgetsDash(wState);
      setTtsSettings((prev) => prev ?? tts);
      setModState(mod);
      setHotkeys(hk);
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
    if (tab !== "integrations") return;
    void refreshIntegrations();
  }, [tab]);

  useEffect(() => {
    if (tab !== "security") return;
    void refreshSecurityTab();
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

  async function handleCopyObsUrl(targetUrl?: string | null, label = "OBS Browser Source") {
    const url = targetUrl ?? obsStatus?.url;
    if (!url) return;
    setObsError(null);
    setObsNotice(null);
    try {
      await navigator.clipboard.writeText(url);
      setObsNotice(`URL (${label}) скопирован в буфер обмена.`);
    } catch (err) {
      setObsError(`Не удалось скопировать URL: ${String(err)}`);
    }
  }

  async function handleUploadMedia(file: File | null) {
    if (!file) return;
    setObsBusy(true);
    setObsError(null);
    setObsNotice(null);
    try {
      const dataUrl = await new Promise<string>((resolve, reject) => {
        const reader = new FileReader();
        reader.onload = () => resolve(String(reader.result ?? ""));
        reader.onerror = () => reject(new Error("Ошибка чтения файла"));
        reader.readAsDataURL(file);
      });
      await invoke("media_import_base64", { filename: file.name, dataBase64: dataUrl });
      setObsNotice(`Медиафайл ${file.name} добавлен в локальную библиотеку.`);
      await refreshObsData();
    } catch (err) {
      setObsError(String(err));
    } finally {
      setObsBusy(false);
    }
  }

  async function handleSaveVariation() {
    setObsBusy(true);
    setObsError(null);
    setObsNotice(null);
    try {
      await invoke("variation_save", {
        input: {
          id: null,
          priority: 10,
          condition_type: varCondType,
          condition: {
            exact_amount_minor:
              varCondType === "exact_amount" ? Math.round((Number(varExactRub) || 0) * 100) : null,
            min_amount_minor:
              varCondType === "amount_range" ? Math.round((Number(varMinRub) || 0) * 100) : null,
            max_amount_minor:
              varCondType === "amount_range" ? Math.round((Number(varMaxRub) || 0) * 100) : null,
            bank_code: varCondType === "bank" ? varBank : null,
          },
          config: {
            name: varName.trim() || "Вариация",
            layout: varLayout,
            bg_color: varBgColor,
            accent_color: varAccentColor,
            text_color: "#ffffff",
            font_family: "Segoe UI, sans-serif",
            animation: varAnim,
            duration_ms: Math.max(2000, Math.round((Number(varDurationSec) || 8) * 1000)),
            volume: Math.max(0, Math.min(100, Number(varVolume) || 80)),
            image_file: varImageFile || null,
            sound_file: varSoundFile || null,
            custom_html: varCustomHtml.trim() || null,
          },
          is_enabled: true,
        },
      });
      setObsNotice("Вариация AlertBox сохранена.");
      await refreshObsData();
    } catch (err) {
      setObsError(String(err));
    } finally {
      setObsBusy(false);
    }
  }

  async function handleSaveGoal() {
    const targetMinor = Math.round((Number(goalTargetRub) || 0) * 100);
    if (targetMinor < 100) {
      setObsError("Укажите целевую сумму не меньше 1 ₽.");
      return;
    }
    setObsBusy(true);
    setObsError(null);
    setObsNotice(null);
    try {
      await invoke("goal_save", {
        input: {
          id: null,
          title: goalTitle.trim() || "Цель сбора",
          target_minor: targetMinor,
        },
      });
      setObsNotice("Цель сбора создана и отправлена в OBS.");
      await refreshObsData();
    } catch (err) {
      setObsError(String(err));
    } finally {
      setObsBusy(false);
    }
  }

  async function handleSaveTts(next: TtsSettings) {
    setObsBusy(true);
    setObsError(null);
    setObsNotice(null);
    try {
      const saved = await invoke<TtsSettings>("tts_save_settings", { settings: next });
      setTtsSettings(saved);
      setObsNotice("Настройки TTS сохранены.");
    } catch (err) {
      setObsError(String(err));
    } finally {
      setObsBusy(false);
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
          DonationAlerts и API
        </button>
        <button
          className={`nav-btn ${tab === "security" ? "active" : ""}`}
          onClick={() => setTab("security")}
        >
          Безопасность и Мастер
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
              <span className="badge">Фаза 2/4 · Локальный OBS-сервер, виджеты, TTS и модерация</span>
              <h2 style={{ margin: "12px 0 6px" }}>OBS-виджеты, озвучка и модерация</h2>
              <div className="row-actions" style={{ marginTop: 12 }}>
                <button
                  className={`btn small ${obsSubTab === "queue" ? "" : "secondary"}`}
                  onClick={() => setObsSubTab("queue")}
                >
                  Сервер и очередь
                </button>
                <button
                  className={`btn small ${obsSubTab === "variations" ? "" : "secondary"}`}
                  onClick={() => setObsSubTab("variations")}
                >
                  Конструктор AlertBox и медиа
                </button>
                <button
                  className={`btn small ${obsSubTab === "goals" ? "" : "secondary"}`}
                  onClick={() => setObsSubTab("goals")}
                >
                  Цели и StreamLabels
                </button>
                <button
                  className={`btn small ${obsSubTab === "tts_mod" ? "" : "secondary"}`}
                  onClick={() => setObsSubTab("tts_mod")}
                >
                  TTS и Модерация
                </button>
              </div>
            </div>

            {obsError && <div className="msg-box error">{obsError}</div>}
            {obsNotice && <div className="msg-box ok">{obsNotice}</div>}

            {obsSubTab === "queue" && (
              <>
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
                        <button
                          className="btn secondary small"
                          onClick={() => setShowObsToken((prev) => !prev)}
                        >
                          {showObsToken ? "Скрыть токен" : "Показать токен"}
                        </button>
                      )}
                    </div>
                  </div>
                  {obsStatus?.error && (
                    <div className="msg-box error" style={{ marginTop: 12, marginBottom: 0 }}>
                      {obsStatus.error}
                    </div>
                  )}
                  {obsStatus?.url && (
                    <div className="list">
                      {(
                        [
                          ["AlertBox", obsStatus.alert_url ?? obsStatus.url],
                          ["Donation Goal", obsStatus.goal_url],
                          ["Статистика (Stats)", obsStatus.stats_url],
                          ["Бегущая строка (Ticker)", obsStatus.ticker_url],
                        ] as [string, string | null][]
                      ).map(
                        ([label, url]) =>
                          url && (
                            <div className="list-item" key={label}>
                              <div style={{ flex: 1, minWidth: 0 }}>
                                <strong>{label}</strong>
                                <div className="mono" style={{ marginTop: 6, fontSize: 12 }}>
                                  {showObsToken ? url : maskObsUrl(url)}
                                </div>
                              </div>
                              <button
                                className="btn small"
                                onClick={() => void handleCopyObsUrl(url, label)}
                              >
                                Копировать
                              </button>
                            </div>
                          )
                      )}
                    </div>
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

            {obsSubTab === "variations" && (
              <>
                <div className="card">
                  <h3 className="section-title">Локальная медиа-библиотека (PNG, GIF, WebM, MP4, MP3, WAV, OGG)</h3>
                  <div className="row" style={{ marginBottom: 12 }}>
                    <input
                      type="file"
                      accept=".png,.gif,.webp,.webm,.mp4,.mp3,.wav,.ogg"
                      onChange={(e) => void handleUploadMedia(e.target.files?.[0] ?? null)}
                    />
                  </div>
                  <div className="list">
                    {(widgetsDash?.media ?? []).map((m) => (
                      <div className="list-item" key={m.file_id}>
                        <div>
                          <strong>{m.file_id}</strong>{" "}
                          <span className="muted">
                            ({m.mime_type}, {Math.round(m.size_bytes / 1024)} КБ)
                          </span>
                        </div>
                        <button
                          className="btn danger small"
                          disabled={obsBusy}
                          onClick={() =>
                            void invoke("media_delete", { fileId: m.file_id }).then(refreshObsData)
                          }
                        >
                          Удалить
                        </button>
                      </div>
                    ))}
                  </div>
                </div>

                <div className="card">
                  <h3 className="section-title">Новая вариация AlertBox + WYSIWYG превью</h3>
                  <div className="grid-2" style={{ marginBottom: 12 }}>
                    <div>
                      <label>Название</label>
                      <input value={varName} onChange={(e) => setVarName(e.target.value)} />
                    </div>
                    <div>
                      <label>Условие срабатывания</label>
                      <select value={varCondType} onChange={(e) => setVarCondType(e.target.value)}>
                        <option value="default">По умолчанию</option>
                        <option value="amount_range">Диапазон сумм</option>
                        <option value="exact_amount">Точная сумма</option>
                        <option value="first_of_stream">Первый донат стрима</option>
                        <option value="bank">Конкретный банк</option>
                      </select>
                    </div>
                  </div>
                  {varCondType === "exact_amount" && (
                    <div style={{ marginBottom: 12 }}>
                      <label>Точная сумма (₽)</label>
                      <input value={varExactRub} onChange={(e) => setVarExactRub(e.target.value)} />
                    </div>
                  )}
                  {varCondType === "amount_range" && (
                    <div className="grid-2" style={{ marginBottom: 12 }}>
                      <div>
                        <label>От (₽)</label>
                        <input value={varMinRub} onChange={(e) => setVarMinRub(e.target.value)} />
                      </div>
                      <div>
                        <label>До (₽)</label>
                        <input value={varMaxRub} onChange={(e) => setVarMaxRub(e.target.value)} />
                      </div>
                    </div>
                  )}
                  {varCondType === "bank" && (
                    <div style={{ marginBottom: 12 }}>
                      <label>Банк</label>
                      <select value={varBank} onChange={(e) => setVarBank(e.target.value)}>
                        {banks.map((b) => (
                          <option key={b.code} value={b.code}>
                            {b.name}
                          </option>
                        ))}
                      </select>
                    </div>
                  )}
                  <div className="grid-2" style={{ marginBottom: 12 }}>
                    <div>
                      <label>Расположение</label>
                      <select value={varLayout} onChange={(e) => setVarLayout(e.target.value)}>
                        <option value="above">Картинка над текстом</option>
                        <option value="below">Картинка под текстом</option>
                        <option value="left">Картинка слева</option>
                        <option value="right">Картинка справа</option>
                        <option value="overlay">Текст поверх фона</option>
                      </select>
                    </div>
                    <div>
                      <label>Анимация</label>
                      <select value={varAnim} onChange={(e) => setVarAnim(e.target.value)}>
                        <option value="fade">Плавная (Fade)</option>
                        <option value="bounce">Прыжок (Bounce)</option>
                        <option value="slide">Выезд (Slide)</option>
                        <option value="zoom">Масштаб (Zoom)</option>
                      </select>
                    </div>
                  </div>
                  <div className="grid-2" style={{ marginBottom: 12 }}>
                    <div>
                      <label>Длительность (с)</label>
                      <input
                        value={varDurationSec}
                        onChange={(e) => setVarDurationSec(e.target.value)}
                      />
                    </div>
                    <div>
                      <label>Громкость звука (0–100)</label>
                      <input value={varVolume} onChange={(e) => setVarVolume(e.target.value)} />
                    </div>
                  </div>
                  <div className="grid-2" style={{ marginBottom: 12 }}>
                    <div>
                      <label>Цвет фона</label>
                      <input value={varBgColor} onChange={(e) => setVarBgColor(e.target.value)} />
                    </div>
                    <div>
                      <label>Акцент суммы</label>
                      <input
                        value={varAccentColor}
                        onChange={(e) => setVarAccentColor(e.target.value)}
                      />
                    </div>
                  </div>
                  <div className="grid-2" style={{ marginBottom: 12 }}>
                    <div>
                      <label>Картинка/Видео из библиотеки</label>
                      <select value={varImageFile} onChange={(e) => setVarImageFile(e.target.value)}>
                        <option value="">Без изображения</option>
                        {(widgetsDash?.media ?? []).map((m) => (
                          <option key={m.file_id} value={m.file_id}>
                            {m.file_id}
                          </option>
                        ))}
                      </select>
                    </div>
                    <div>
                      <label>Звук из библиотеки</label>
                      <select value={varSoundFile} onChange={(e) => setVarSoundFile(e.target.value)}>
                        <option value="">Без звука</option>
                        {(widgetsDash?.media ?? []).map((m) => (
                          <option key={m.file_id} value={m.file_id}>
                            {m.file_id}
                          </option>
                        ))}
                      </select>
                    </div>
                  </div>
                  <div style={{ marginBottom: 12 }}>
                    <label>
                      Режим Pro: кастомный HTML (плейсхолдеры: {"{{donor}}"}, {"{{amount}}"},{" "}
                      {"{{currency}}"}, {"{{message}}"}, {"{{bank}}"})
                    </label>
                    <input
                      value={varCustomHtml}
                      onChange={(e) => setVarCustomHtml(e.target.value)}
                      placeholder="Оставьте пустым для стандартного макета"
                    />
                  </div>
                  <div
                    style={{
                      padding: 18,
                      borderRadius: 14,
                      background: varBgColor,
                      textAlign: "center",
                      marginBottom: 12,
                      border: "1px solid #1f293d",
                    }}
                  >
                    <div style={{ fontWeight: 700, fontSize: 18 }}>
                      WYSIWYG Превью: {testDonor || "SuperViewer"}
                    </div>
                    <div style={{ color: varAccentColor, fontSize: 22, fontWeight: 800 }}>
                      {testAmountRub || "500"} RUB
                    </div>
                    <div className="muted">{testMessage || "Тестовое сообщение"}</div>
                  </div>
                  <button
                    className="btn"
                    disabled={obsBusy}
                    onClick={() => void handleSaveVariation()}
                  >
                    Сохранить вариацию
                  </button>
                </div>

                <div className="card">
                  <h3 className="section-title">
                    Активные вариации ({widgetsDash?.variations.length ?? 0})
                  </h3>
                  <div className="list">
                    {(widgetsDash?.variations ?? []).map((v) => (
                      <div className="list-item" key={v.id}>
                        <div>
                          <strong>{v.config.name}</strong> ·{" "}
                          <span className="pill off">{v.condition_type}</span> ·{" "}
                          <span className="muted">
                            {v.config.layout}, {v.config.animation}, {v.config.duration_ms / 1000}с
                          </span>
                        </div>
                        <button
                          className="btn danger small"
                          disabled={obsBusy}
                          onClick={() =>
                            void invoke("variation_delete", { id: v.id }).then(refreshObsData)
                          }
                        >
                          Удалить
                        </button>
                      </div>
                    ))}
                  </div>
                </div>
              </>
            )}

            {obsSubTab === "goals" && (
              <>
                <div className="card">
                  <h3 className="section-title">Создать цель сбора (Donation Goal)</h3>
                  <div className="grid-2" style={{ marginBottom: 12 }}>
                    <div>
                      <label>Название цели</label>
                      <input value={goalTitle} onChange={(e) => setGoalTitle(e.target.value)} />
                    </div>
                    <div>
                      <label>Целевая сумма (₽)</label>
                      <input
                        value={goalTargetRub}
                        onChange={(e) => setGoalTargetRub(e.target.value)}
                      />
                    </div>
                  </div>
                  <div className="row-actions">
                    <button className="btn" disabled={obsBusy} onClick={() => void handleSaveGoal()}>
                      Создать цель
                    </button>
                    <button
                      className="btn secondary"
                      disabled={obsBusy}
                      onClick={() =>
                        void invoke<string[]>("stream_labels_export_now").then((files) =>
                          setObsNotice(`Обновлены .txt файлы StreamLabels (${files.length} шт.).`)
                        )
                      }
                    >
                      Экспортировать StreamLabels (.txt)
                    </button>
                  </div>
                </div>

                <div className="card">
                  <h3 className="section-title">Цели сбора и статистика стрима</h3>
                  {widgetsDash?.stats && (
                    <div className="relay-grid" style={{ marginBottom: 12 }}>
                      <div>
                        Всего собрано:{" "}
                        <strong>
                          {formatMinorAmount(widgetsDash.stats.total_amount_minor, "RUB")}
                        </strong>
                      </div>
                      <div>
                        Донатов: <strong>{widgetsDash.stats.donations_count}</strong>
                      </div>
                    </div>
                  )}
                  <div className="list">
                    {(widgetsDash?.goals ?? []).map((g) => (
                      <div className="list-item" key={g.id}>
                        <div>
                          <strong>{g.title}</strong>
                          <div className="muted">
                            {formatMinorAmount(g.current_minor + g.manual_offset_minor, g.currency)}{" "}
                            / {formatMinorAmount(g.target_minor, g.currency)}
                          </div>
                        </div>
                        <div className="row-actions">
                          <button
                            className="btn secondary small"
                            disabled={obsBusy}
                            onClick={() =>
                              void invoke("goal_adjust_offset", {
                                id: g.id,
                                deltaMinor: 10000,
                              }).then(refreshObsData)
                            }
                          >
                            +100 ₽
                          </button>
                          <button
                            className="btn secondary small"
                            disabled={obsBusy}
                            onClick={() =>
                              void invoke("goal_reset", { id: g.id }).then(refreshObsData)
                            }
                          >
                            Сброс
                          </button>
                          <button
                            className="btn danger small"
                            disabled={obsBusy}
                            onClick={() =>
                              void invoke("goal_delete", { id: g.id }).then(refreshObsData)
                            }
                          >
                            Удалить
                          </button>
                        </div>
                      </div>
                    ))}
                  </div>
                </div>
              </>
            )}

            {obsSubTab === "tts_mod" && (
              <>
                {ttsSettings && (
                  <div className="card">
                    <div className="row-between">
                      <h3 className="section-title">Озвучка донатов (TTS)</h3>
                      <label className="checkbox-row">
                        <input
                          type="checkbox"
                          checked={ttsSettings.enabled}
                          onChange={(e) =>
                            setTtsSettings({ ...ttsSettings, enabled: e.target.checked })
                          }
                        />
                        Включить TTS
                      </label>
                    </div>
                    <div className="grid-2" style={{ marginBottom: 12 }}>
                      <div>
                        <label>Движок озвучки</label>
                        <select
                          value={ttsSettings.provider}
                          onChange={(e) =>
                            setTtsSettings({
                              ...ttsSettings,
                              provider: e.target.value as TtsSettings["provider"],
                            })
                          }
                        >
                          <option value="windows_sapi">Windows OneCore / SAPI (офлайн)</option>
                          <option value="local_onnx">Локальный ONNX (Silero / Piper CLI)</option>
                          <option value="byok_http">BYOK Облако (внешний ключ)</option>
                        </select>
                      </div>
                      <div>
                        <label>Мин. сумма для TTS (₽)</label>
                        <input
                          value={Math.round(ttsSettings.min_amount_minor / 100)}
                          onChange={(e) =>
                            setTtsSettings({
                              ...ttsSettings,
                              min_amount_minor: Math.max(0, Number(e.target.value) || 0) * 100,
                            })
                          }
                        />
                      </div>
                    </div>
                    <div className="grid-2" style={{ marginBottom: 12 }}>
                      <div>
                        <label>Скорость (-10..10)</label>
                        <input
                          value={ttsSettings.rate}
                          onChange={(e) =>
                            setTtsSettings({ ...ttsSettings, rate: Number(e.target.value) || 0 })
                          }
                        />
                      </div>
                      <div>
                        <label>Громкость (0..100)</label>
                        <input
                          value={ttsSettings.volume}
                          onChange={(e) =>
                            setTtsSettings({ ...ttsSettings, volume: Number(e.target.value) || 85 })
                          }
                        />
                      </div>
                    </div>
                    {ttsSettings.provider === "local_onnx" && (
                      <div style={{ marginBottom: 12 }}>
                        <label>Команда ONNX TTS (получает текст в $DIDONATE_TTS_TEXT)</label>
                        <input
                          value={ttsSettings.onnx_command}
                          onChange={(e) =>
                            setTtsSettings({ ...ttsSettings, onnx_command: e.target.value })
                          }
                          placeholder="piper.exe --model ru_RU.onnx"
                        />
                      </div>
                    )}
                    <div className="row-actions">
                      <button
                        className="btn small"
                        disabled={obsBusy}
                        onClick={() => void handleSaveTts(ttsSettings)}
                      >
                        Сохранить TTS
                      </button>
                      <button
                        className="btn secondary small"
                        onClick={() => void invoke("tts_test", { text: testMessage || null })}
                      >
                        Тест TTS
                      </button>
                      <button
                        className="btn danger small"
                        onClick={() => void invoke("tts_stop")}
                      >
                        Стоп TTS
                      </button>
                    </div>
                  </div>
                )}

                <div className="card">
                  <div className="row-between">
                    <h3 className="section-title">Модерация и стоп-слова</h3>
                    <label className="checkbox-row">
                      <input
                        type="checkbox"
                        checked={modState?.config.premoderation_enabled ?? false}
                        onChange={(e) =>
                          void invoke<ModerationState>("moderation_set_config", {
                            config: { premoderation_enabled: e.target.checked },
                          }).then(setModState)
                        }
                      />
                      Режим премодерации
                    </label>
                  </div>

                  <div className="grid-2" style={{ marginTop: 12, marginBottom: 12 }}>
                    <div>
                      <label>Тип правила</label>
                      <select value={ruleType} onChange={(e) => setRuleType(e.target.value)}>
                        <option value="stop_word">Стоп-слово</option>
                        <option value="blocked_nick">Чёрный список ников</option>
                      </select>
                    </div>
                    <div>
                      <label>Действие</label>
                      <select value={ruleAction} onChange={(e) => setRuleAction(e.target.value)}>
                        <option value="mask">Заменить на ***</option>
                        <option value="block">Отклонить донат</option>
                      </select>
                    </div>
                  </div>
                  <div className="row" style={{ marginBottom: 12 }}>
                    <input
                      value={rulePattern}
                      onChange={(e) => setRulePattern(e.target.value)}
                      placeholder="Слово или никнейм"
                    />
                    <button
                      className="btn small"
                      disabled={obsBusy || !rulePattern.trim()}
                      onClick={() =>
                        void invoke<ModerationState>("moderation_add_rule", {
                          input: { rule_type: ruleType, pattern: rulePattern, action: ruleAction },
                        }).then((next) => {
                          setModState(next);
                          setRulePattern("");
                        })
                      }
                    >
                      Добавить
                    </button>
                  </div>

                  <div className="list">
                    {(modState?.rules ?? []).map((r) => (
                      <div className="list-item" key={r.id}>
                        <div>
                          <strong>{r.pattern}</strong> ·{" "}
                          <span className="pill off">{r.rule_type}</span> ·{" "}
                          <span className="muted">{r.action}</span>
                        </div>
                        <button
                          className="btn danger small"
                          onClick={() =>
                            void invoke<ModerationState>("moderation_delete_rule", {
                              id: r.id,
                            }).then(setModState)
                          }
                        >
                          Удалить
                        </button>
                      </div>
                    ))}
                  </div>

                  {(modState?.pending.length ?? 0) > 0 && (
                    <div style={{ marginTop: 16 }}>
                      <h4 className="section-title small">
                        Очередь премодерации ({modState?.pending.length})
                      </h4>
                      <div className="list">
                        {(modState?.pending ?? []).map((p) => (
                          <div className="list-item" key={p.id}>
                            <div>
                              <strong>{p.donor_name ?? "Аноним"}</strong> ·{" "}
                              {formatMinorAmount(p.amount_minor, p.currency)}
                              <div className="muted">{p.message || "(без текста)"}</div>
                            </div>
                            <div className="row-actions">
                              <button
                                className="btn small"
                                onClick={() =>
                                  void invoke<ModerationState>("moderation_decide", {
                                    donationId: p.id,
                                    decision: "approve",
                                  }).then((s) => {
                                    setModState(s);
                                    void refreshObsData();
                                  })
                                }
                              >
                                Одобрить
                              </button>
                              <button
                                className="btn secondary small"
                                onClick={() =>
                                  void invoke<ModerationState>("moderation_decide", {
                                    donationId: p.id,
                                    decision: "hide_text",
                                  }).then((s) => {
                                    setModState(s);
                                    void refreshObsData();
                                  })
                                }
                              >
                                Без текста
                              </button>
                              <button
                                className="btn danger small"
                                onClick={() =>
                                  void invoke<ModerationState>("moderation_decide", {
                                    donationId: p.id,
                                    decision: "reject",
                                  }).then((s) => {
                                    setModState(s);
                                    void refreshObsData();
                                  })
                                }
                              >
                                Отклонить
                              </button>
                            </div>
                          </div>
                        ))}
                      </div>
                    </div>
                  )}
                </div>

                <div className="card">
                  <h3 className="section-title">Глобальные горячие клавиши Windows</h3>
                  <div className="list">
                    {hotkeys.map((h) => (
                      <div className="list-item" key={h.action}>
                        <span>{h.description}</span>
                        <span className="pill on">{h.shortcut}</span>
                      </div>
                    ))}
                  </div>
                </div>
              </>
            )}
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

        {tab === "integrations" && (
          <>
            <div className="card">
              <span className="badge">Фаза 5 · Внешние интеграции и локальный API</span>
              <h2 style={{ margin: "12px 0 6px" }}>DonationAlerts, Webhooks, Twitch Chat и API</h2>
              <p style={{ margin: 0, color: "#94a3b8", fontSize: 14 }}>
                Асинхронная очередь доставки (<code>forward_deliveries</code>) с экспоненциальным
                backoff (5с → 15с → 60с → 5мин) работает в фоне и не задерживает локальные алерты OBS.
              </p>
            </div>

            {intgError && <div className="msg-box error">{intgError}</div>}
            {intgNotice && <div className="msg-box ok">{intgNotice}</div>}

            <div className="card">
              <div className="row-between">
                <h3 className="section-title">DonationAlerts API (custom_alert)</h3>
                <label className="checkbox-row">
                  <input
                    type="checkbox"
                    checked={daEnabled}
                    onChange={(e) => setDaEnabled(e.target.checked)}
                  />
                  Включить отправку в DA
                </label>
              </div>
              <div className="msg-box warn" style={{ marginTop: 10 }}>
                Интеграция отправляет полноценный визуальный/звуковой алерт в виджеты DA через{" "}
                <code>POST /api/v1/custom_alert</code> (scope <code>oauth-custom_alert-store</code>),
                но по ограничениям API DA не создаёт фиктивную финансовую операцию в балансе DA.
              </div>
              <div className="grid-2" style={{ marginBottom: 12 }}>
                <div>
                  <label>Шаблон заголовка</label>
                  <input value={daHeaderTpl} onChange={(e) => setDaHeaderTpl(e.target.value)} />
                </div>
                <div>
                  <label>
                    OAuth Bearer токен (
                    {intgDash?.donationalerts.has_token ? "сохранён в Credential Manager" : "не задан"})
                  </label>
                  <input
                    type="password"
                    value={daToken}
                    onChange={(e) => setDaToken(e.target.value)}
                    placeholder="Оставьте пустым, чтобы не менять"
                  />
                </div>
              </div>
              <div className="row-actions">
                <button
                  className="btn small"
                  disabled={intgBusy}
                  onClick={() => {
                    setIntgBusy(true);
                    setIntgError(null);
                    setIntgNotice(null);
                    void invoke<IntegrationsDashboardState>("integration_save_donationalerts", {
                      enabled: daEnabled,
                      config: {
                        api_base_url: "https://www.donationalerts.com",
                        header_template: daHeaderTpl,
                        image_url: null,
                        sound_url: null,
                      },
                      accessToken: daToken.trim() || null,
                    })
                      .then((next) => {
                        setIntgDash(next);
                        setDaToken("");
                        setIntgNotice("Настройки DonationAlerts сохранены.");
                      })
                      .catch((err) => setIntgError(String(err)))
                      .finally(() => setIntgBusy(false));
                  }}
                >
                  Сохранить DA
                </button>
                <button
                  className="btn secondary small"
                  disabled={intgBusy}
                  onClick={() => {
                    setIntgBusy(true);
                    setIntgError(null);
                    void invoke("integration_test_forward", { provider: "donationalerts" })
                      .then(() => setIntgNotice("Тестовый алерт отправлен в DonationAlerts."))
                      .catch((err) => setIntgError(String(err)))
                      .finally(() => setIntgBusy(false));
                  }}
                >
                  Тест DA
                </button>
              </div>
            </div>

            <div className="card">
              <div className="row-between">
                <h3 className="section-title">Outgoing Webhooks (HMAC-SHA256)</h3>
                <label className="checkbox-row">
                  <input
                    type="checkbox"
                    checked={whEnabled}
                    onChange={(e) => setWhEnabled(e.target.checked)}
                  />
                  Включить Webhook
                </label>
              </div>
              <div className="grid-2" style={{ marginTop: 10, marginBottom: 12 }}>
                <div>
                  <label>URL (Streamer.bot, SAMMI, Discord, n8n)</label>
                  <input
                    value={whUrl}
                    onChange={(e) => setWhUrl(e.target.value)}
                    placeholder="https://example.com/webhook"
                  />
                </div>
                <div>
                  <label>
                    HMAC-секрет X-DiDonate-Signature (
                    {intgDash?.webhook.has_secret ? "сохранён" : "не задан"})
                  </label>
                  <input
                    type="password"
                    value={whSecret}
                    onChange={(e) => setWhSecret(e.target.value)}
                    placeholder="Оставьте пустым, чтобы не менять"
                  />
                </div>
              </div>
              <div className="row-actions">
                <button
                  className="btn small"
                  disabled={intgBusy}
                  onClick={() => {
                    setIntgBusy(true);
                    setIntgError(null);
                    void invoke<IntegrationsDashboardState>("integration_save_webhook", {
                      enabled: whEnabled,
                      url: whUrl,
                      secret: whSecret.trim() || null,
                    })
                      .then((next) => {
                        setIntgDash(next);
                        setWhSecret("");
                        setIntgNotice("Настройки Webhook сохранены.");
                      })
                      .catch((err) => setIntgError(String(err)))
                      .finally(() => setIntgBusy(false));
                  }}
                >
                  Сохранить Webhook
                </button>
                <button
                  className="btn secondary small"
                  disabled={intgBusy}
                  onClick={() => {
                    setIntgBusy(true);
                    setIntgError(null);
                    void invoke("integration_test_forward", { provider: "webhook" })
                      .then(() => setIntgNotice("Тестовый Webhook доставлен."))
                      .catch((err) => setIntgError(String(err)))
                      .finally(() => setIntgBusy(false));
                  }}
                >
                  Тест Webhook
                </button>
              </div>
            </div>

            <div className="card">
              <div className="row-between">
                <h3 className="section-title">Twitch Chat Bot (анонс донатов в чат)</h3>
                <label className="checkbox-row">
                  <input
                    type="checkbox"
                    checked={tcEnabled}
                    onChange={(e) => setTcEnabled(e.target.checked)}
                  />
                  Включить анонс в чат
                </label>
              </div>
              <div className="grid-2" style={{ marginTop: 10, marginBottom: 12 }}>
                <div>
                  <label>Twitch Client ID</label>
                  <input value={tcClientId} onChange={(e) => setTcClientId(e.target.value)} />
                </div>
                <div>
                  <label>Broadcaster ID</label>
                  <input
                    value={tcBroadcasterId}
                    onChange={(e) => setTcBroadcasterId(e.target.value)}
                  />
                </div>
              </div>
              <div className="grid-2" style={{ marginBottom: 12 }}>
                <div>
                  <label>Sender ID</label>
                  <input value={tcSenderId} onChange={(e) => setTcSenderId(e.target.value)} />
                </div>
                <div>
                  <label>
                    Chat OAuth Token ({intgDash?.twitch_chat.has_token ? "сохранён" : "не задан"})
                  </label>
                  <input
                    type="password"
                    value={tcToken}
                    onChange={(e) => setTcToken(e.target.value)}
                    placeholder="Оставьте пустым, чтобы не менять"
                  />
                </div>
              </div>
              <div style={{ marginBottom: 12 }}>
                <label>Шаблон сообщения в чат</label>
                <input value={tcTemplate} onChange={(e) => setTcTemplate(e.target.value)} />
              </div>
              <button
                className="btn small"
                disabled={intgBusy}
                onClick={() => {
                  setIntgBusy(true);
                  setIntgError(null);
                  void invoke<IntegrationsDashboardState>("integration_save_twitch_chat", {
                    enabled: tcEnabled,
                    config: {
                      client_id: tcClientId,
                      broadcaster_id: tcBroadcasterId,
                      sender_id: tcSenderId,
                      template: tcTemplate,
                    },
                    accessToken: tcToken.trim() || null,
                  })
                    .then((next) => {
                      setIntgDash(next);
                      setTcToken("");
                      setIntgNotice("Настройки Twitch Chat сохранены.");
                    })
                    .catch((err) => setIntgError(String(err)))
                    .finally(() => setIntgBusy(false));
                }}
              >
                Сохранить Twitch Chat
              </button>
            </div>

            <div className="card">
              <h3 className="section-title">Локальный Event/REST API и задел v1.1+</h3>
              <div className="mono" style={{ fontSize: 12, marginBottom: 10 }}>
                REST: {(obsStatus?.api_base_url ?? "http://127.0.0.1:39110/api/v1") + "/donations"} ·{" "}
                {"/stats"} · {"/goals"}
                <br />
                WebSocket: ws://127.0.0.1:39110/api/v1/events/ws
                <br />
                Заголовок: Authorization: Bearer &lt;obs_widget_token&gt;
              </div>
              <p className="muted" style={{ marginBottom: 10 }}>
                В будущих версиях (v1.1+) подготовлены интерфейсы <code>DonationForwarder</code>:{" "}
                DonatePay, StreamElements и OBS WebSocket v5 (триггеры сцен).
              </p>
              <h4 className="section-title small">
                Очередь доставок ({intgDash?.deliveries.length ?? 0})
              </h4>
              <div className="list">
                {(intgDash?.deliveries ?? []).map((d) => (
                  <div className="list-item" key={d.id}>
                    <div>
                      <strong>{d.integration_id}</strong> · донат <code>{d.donation_id}</code> ·{" "}
                      попыток: {d.attempts}
                      {d.last_error && <div className="muted">{d.last_error}</div>}
                    </div>
                    <span className={`pill ${d.status === "delivered" ? "on" : "off"}`}>
                      {d.status}
                    </span>
                  </div>
                ))}
              </div>
            </div>
          </>
        )}

        {tab === "security" && (
          <>
            <div className="card">
              <span className="badge">Фаза 6 · Мастер запуска и аудит сети</span>
              <h2 style={{ margin: "12px 0 6px" }}>Мастер первого запуска и монитор сети</h2>
              <p style={{ margin: 0, color: "#94a3b8", fontSize: 14 }}>
                Проверьте готовность всех подсистем и контролируйте домены, к которым обращается
                приложение.
              </p>
            </div>

            {secError && <div className="msg-box error">{secError}</div>}
            {secNotice && <div className="msg-box ok">{secNotice}</div>}

            <div className="card">
              <h3 className="section-title">Чек-лист первого запуска</h3>
              <div className="list">
                <div className="list-item">
                  <div>
                    <strong>1. Аккаунт Twitch и режим хранения карт</strong>
                    <div className="muted">
                      {account?.authenticated
                        ? `Авторизован (${account.profile?.user.twitch_login ?? "OK"})`
                        : "Не авторизован"}
                    </div>
                  </div>
                  <div className="row-actions">
                    <span className={`pill ${account?.authenticated ? "on" : "off"}`}>
                      {account?.authenticated ? "Готово" : "Ожидает"}
                    </span>
                    <button className="btn secondary small" onClick={() => setTab("account")}>
                      Открыть
                    </button>
                  </div>
                </div>

                <div className="list-item">
                  <div>
                    <strong>2. Локальный OBS-сервер (127.0.0.1:39110)</strong>
                    <div className="muted">
                      {obsStatus?.url ? "Запущен с 256-bit токеном" : "Не запущен"}
                    </div>
                  </div>
                  <div className="row-actions">
                    <span className={`pill ${obsStatus?.url ? "on" : "off"}`}>
                      {obsStatus?.url ? "Готово" : "Ошибка"}
                    </span>
                    <button
                      className="btn small"
                      onClick={() => {
                        setSecError(null);
                        setSecNotice(null);
                        void invoke("alert_test_donation", {
                          input: {
                            donor_name: "OnboardingTest",
                            amount_minor: 50000,
                            currency: "RUB",
                            message: "Проверка OBS из мастера запуска!",
                            bank_code: "tbank",
                          },
                        })
                          .then(() =>
                            setSecNotice("Тестовый алерт отправлен в OBS и сохранён в БД.")
                          )
                          .catch((err) => setSecError(String(err)));
                      }}
                    >
                      Тестовый алерт
                    </button>
                  </div>
                </div>

                <div className="list-item">
                  <div>
                    <strong>3. Мониторинг банков и Stream-Safe защита</strong>
                    <div className="muted">
                      Активных мониторингов:{" "}
                      {(banksDash?.banks ?? []).filter((b) => b.state === "monitoring").length}
                    </div>
                  </div>
                  <div className="row-actions">
                    <span
                      className={`pill ${
                        (banksDash?.banks ?? []).some((b) => b.state === "monitoring") ? "on" : "off"
                      }`}
                    >
                      {(banksDash?.banks ?? []).some((b) => b.state === "monitoring")
                        ? "Активен"
                        : "Не подключён"}
                    </span>
                    <button className="btn secondary small" onClick={() => setTab("banks")}>
                      Настроить
                    </button>
                  </div>
                </div>
              </div>
            </div>

            <div className="card">
              <div className="row-between">
                <h3 className="section-title">Монитор сетевых подключений ({netLog.length})</h3>
                <button
                  className="btn secondary small"
                  onClick={() => void refreshSecurityTab()}
                >
                  Обновить
                </button>
              </div>
              <div className="list">
                {netLog.map((entry, idx) => (
                  <div className="list-item" key={`${entry.timestamp}-${idx}`}>
                    <div>
                      <strong>{entry.host}</strong> ·{" "}
                      <span className="pill off">{entry.category}</span>
                      <div className="muted">{formatDate(entry.timestamp)}</div>
                    </div>
                    <span className={`pill ${entry.allowed ? "on" : "off"}`}>
                      {entry.allowed ? "Разрешён" : "Заблокирован"}
                    </span>
                  </div>
                ))}
              </div>
            </div>
          </>
        )}
      </main>
    </div>
  );
}
