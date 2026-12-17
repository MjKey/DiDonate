use donate_core::{sanitize_inline_text, BankCode, DEFAULT_COMMENT_PREFIX};

use crate::adapters::adapter_meta;

pub fn build_observer_script(bank: BankCode, comment_prefix: &str, blur_enabled: bool) -> String {
    let meta = adapter_meta(bank);
    let prefix = {
        let cleaned = sanitize_inline_text(comment_prefix);
        if cleaned.is_empty() {
            DEFAULT_COMMENT_PREFIX.to_owned()
        } else {
            cleaned
        }
    };
    let bank_code_json =
        serde_json::to_string(bank.as_str()).unwrap_or_else(|_| "\"custom\"".into());
    let prefix_json = serde_json::to_string(&prefix).unwrap_or_else(|_| "\"\"".into());
    let hints_json = serde_json::to_string(meta.history_url_hints).unwrap_or_else(|_| "[]".into());
    let blur_flag = if blur_enabled { "true" } else { "false" };

    format!(
        r#"(() => {{
  if (window.__didonateObserverLoaded) return;
  window.__didonateObserverLoaded = true;

  const BANK_CODE = {bank_code_json};
  const COMMENT_PREFIX = {prefix_json};
  const HISTORY_HINTS = {hints_json};
  const STYLE_ID = "didonate-stream-safe-css";
  let blurActive = {blur_flag};

  function invokeTauri(cmd, args) {{
    try {{
      const tauri = window.__TAURI__;
      if (tauri && tauri.core && typeof tauri.core.invoke === "function") {{
        return tauri.core.invoke(cmd, args).catch(() => undefined);
      }}
    }} catch (_) {{}}
    return Promise.resolve();
  }}

  function applyBlurCss(enabled) {{
    blurActive = Boolean(enabled);
    const existing = document.getElementById(STYLE_ID);
    if (!blurActive) {{
      if (existing) existing.remove();
      return;
    }}
    if (existing) return;
    const style = document.createElement("style");
    style.id = STYLE_ID;
    style.textContent = [
      "[class*='balance'], [class*='Balance'], [data-qa*='balance'],",
      "[class*='account-number'], [class*='cardNumber'], [class*='card-number'],",
      "[class*='amount']:not([data-didonate-safe='1']) {{",
      "  filter: blur(8px) !important;",
      "  transition: filter 0.15s ease;",
      "}}",
      "[class*='balance']:hover, [class*='Balance']:hover {{",
      "  filter: blur(4px) !important;",
      "}}"
    ].join("\n");
    (document.head || document.documentElement).appendChild(style);
  }}

  window.__didonateSetBlur = applyBlurCss;
  if (document.readyState === "loading") {{
    document.addEventListener("DOMContentLoaded", () => applyBlurCss(blurActive));
  }} else {{
    applyBlurCss(blurActive);
  }}

  function matchesHistoryUrl(url) {{
    const lower = String(url || "").toLowerCase();
    return HISTORY_HINTS.some((hint) => lower.includes(String(hint).toLowerCase()));
  }}

  function handlePayload(url, status, rawText) {{
    if (status === 401 || status === 403) {{
      invokeTauri("bank_report_session_expired", {{
        bankCode: BANK_CODE,
        reason: "HTTP " + status
      }});
      return;
    }}
    if (!rawText || !matchesHistoryUrl(url)) return;
    invokeTauri("bank_ingest_payload", {{
      bankCode: BANK_CODE,
      rawJson: rawText,
      isBaseline: false
    }});
  }}

  if (typeof window.fetch === "function") {{
    const origFetch = window.fetch.bind(window);
    window.fetch = async function (...args) {{
      const resp = await origFetch(...args);
      try {{
        const reqUrl = typeof args[0] === "string" ? args[0] : (args[0] && args[0].url) || resp.url;
        if (resp.status === 401 || resp.status === 403 || matchesHistoryUrl(reqUrl)) {{
          const clone = resp.clone();
          clone.text().then((txt) => handlePayload(reqUrl, resp.status, txt)).catch(() => undefined);
        }}
      }} catch (_) {{}}
      return resp;
    }};
  }}

  if (typeof window.XMLHttpRequest === "function") {{
    const origOpen = XMLHttpRequest.prototype.open;
    const origSend = XMLHttpRequest.prototype.send;
    XMLHttpRequest.prototype.open = function (method, url, ...rest) {{
      this.__didonateUrl = String(url || "");
      return origOpen.call(this, method, url, ...rest);
    }};
    XMLHttpRequest.prototype.send = function (...args) {{
      this.addEventListener("load", () => {{
        try {{
          if (typeof this.responseText === "string") {{
            handlePayload(this.__didonateUrl || "", this.status, this.responseText);
          }}
        }} catch (_) {{}}
      }});
      return origSend.apply(this, args);
    }};
  }}

  const seenDom = new Set();
  function scanDom() {{
    if (!document.body) return;
    const prefixLower = COMMENT_PREFIX.toLowerCase();
    const candidates = [];
    const nodes = document.body.querySelectorAll("div, li, tr, article, section");
    for (const el of nodes) {{
      const text = (el.innerText || "").trim();
      if (!text || text.length > 600) continue;
      if (!text.toLowerCase().includes(prefixLower)) continue;
      if (seenDom.has(text)) continue;
      seenDom.add(text);
      if (seenDom.size > 500) seenDom.clear();
      candidates.push({{ text, occurred_at_unix: Math.floor(Date.now() / 1000) }});
    }}
    if (candidates.length > 0) {{
      invokeTauri("bank_ingest_dom", {{
        bankCode: BANK_CODE,
        candidates,
        isBaseline: false
      }});
    }}
  }}

  let scanTimer = null;
  function scheduleScan() {{
    if (scanTimer) return;
    scanTimer = setTimeout(() => {{
      scanTimer = null;
      scanDom();
    }}, 400);
  }}

  const observer = new MutationObserver(scheduleScan);
  const startObserver = () => {{
    if (!document.body) return;
    observer.observe(document.body, {{ childList: true, subtree: true }});
    scheduleScan();
  }};
  if (document.body) startObserver();
  else document.addEventListener("DOMContentLoaded", startObserver);

  function scheduleGentlePoll() {{
    const baseMs = 15000 + Math.floor(Math.random() * 15000);
    const jitterMs = Math.floor(Math.random() * 8000) - 4000;
    setTimeout(() => {{
      scanDom();
      scheduleGentlePoll();
    }}, Math.max(11000, baseMs + jitterMs));
  }}
  scheduleGentlePoll();
}})();
"#
    )
}
