import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

interface AppInfo {
  name: string;
  version: string;
  mode: string;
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

type Tab = "core" | "banks" | "obs" | "integrations";

export default function App() {
  const [tab, setTab] = useState<Tab>("core");
  const [appInfo, setAppInfo] = useState<AppInfo | null>(null);
  const [banks, setBanks] = useState<BankItem[]>([]);
  const [bankCode, setBankCode] = useState("tbank");
  const [nick, setNick] = useState("SuperViewer");
  const [msg, setMsg] = useState("Проверка ядра DiDonate!");
  const [formatted, setFormatted] = useState<FormattedComment | null>(null);
  const [parsed, setParsed] = useState<ParsedComment | null>(null);
  const [cardInput, setCardInput] = useState("2202 2012 3456 7895");
  const [cardStatus, setCardStatus] = useState<string>("");

  useEffect(() => {
    invoke<AppInfo>("get_app_info")
      .then(setAppInfo)
      .catch(() => setAppInfo({ name: "DiDonate", version: "0.1.0", mode: "Preview" }));

    invoke<BankItem[]>("get_supported_banks")
      .then((list) => {
        setBanks(list);
        if (list.length > 0) setBankCode(list[0].code);
      })
      .catch(() => undefined);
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

  return (
    <div className="layout">
      <aside className="sidebar">
        <div className="brand">DiDonate</div>
        <div className="sub">
          {appInfo ? `v${appInfo.version} · ${appInfo.mode}` : "Rust Desktop Client"}
        </div>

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

        {tab !== "core" && (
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
