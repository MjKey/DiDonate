import { PaymentSystemType } from "./types";

export const DEFAULT_COMMENT_PREFIX = "Благотворительный донат [Подарок]";

export interface BankOption {
  code: string;
  name: string;
  short_name: string;
  accent_color: string;
  max_comment_length: number;
  supports_interbank_comment: boolean;
  priority: number;
}

export const FALLBACK_BANKS: BankOption[] = [
  {
    code: "tbank",
    name: "Т-Банк (Тинькофф)",
    short_name: "Т-Банк",
    accent_color: "#FFDD2D",
    max_comment_length: 200,
    supports_interbank_comment: false,
    priority: 1,
  },
  {
    code: "sber",
    name: "Сбербанк Онлайн",
    short_name: "Сбербанк",
    accent_color: "#21A038",
    max_comment_length: 150,
    supports_interbank_comment: false,
    priority: 1,
  },
  {
    code: "alfa",
    name: "Альфа-Банк",
    short_name: "Альфа-Банк",
    accent_color: "#EF3124",
    max_comment_length: 140,
    supports_interbank_comment: false,
    priority: 1,
  },
];

export function sanitizeInlineText(raw: string): string {
  return raw.replace(/[\u0000-\u001F\u007F\s]+/g, " ").trim();
}

export interface FormattedCommentResult {
  text: string;
  charCount: number;
  maxChars: number;
  remainingForMessage: number;
  truncated: boolean;
}

export function formatDonationComment(params: {
  nickname?: string;
  message?: string;
  maxChars?: number;
  prefix?: string;
  maxNickLen?: number;
}): FormattedCommentResult {
  const maxChars = params.maxChars ?? 140;
  const maxNickLen = params.maxNickLen ?? 32;
  const cleanPrefix = sanitizeInlineText(params.prefix ?? "") || DEFAULT_COMMENT_PREFIX;

  const rawNick = sanitizeInlineText(params.nickname ?? "");
  const cleanNick = rawNick ? Array.from(rawNick).slice(0, maxNickLen).join("").trimEnd() : "";
  const cleanMsg = sanitizeInlineText(params.message ?? "");

  const head = cleanNick ? `${cleanPrefix} от ${cleanNick}` : cleanPrefix;
  const headChars = Array.from(head);
  const sep = " - ";

  let text = head;
  let truncated = false;

  if (cleanMsg) {
    const budget = Math.max(0, maxChars - headChars.length - sep.length);
    if (budget === 0) {
      text = headChars.slice(0, maxChars).join("").trimEnd();
      truncated = true;
    } else {
      const msgChars = Array.from(cleanMsg);
      const cutMsg = msgChars.slice(0, budget).join("").trimEnd();
      truncated = msgChars.length > budget;
      text = cutMsg ? `${head}${sep}${cutMsg}` : head;
    }
  } else if (headChars.length > maxChars) {
    text = headChars.slice(0, maxChars).join("").trimEnd();
    truncated = true;
  }

  const charCount = Array.from(text).length;
  const minWithSep = headChars.length + sep.length;
  const remainingForMessage =
    charCount >= maxChars
      ? 0
      : charCount > headChars.length
        ? Math.max(0, maxChars - charCount)
        : Math.max(0, maxChars - minWithSep);

  return {
    text,
    charCount,
    maxChars,
    remainingForMessage,
    truncated,
  };
}

export function formatCardGroupsClient(digits: string): string {
  return digits.replace(/(\d{4})(?=\d)/g, "$1 ");
}

export function detectPaymentSystemClient(digits: string): PaymentSystemType {
  if (digits.length < 4) return "unknown";
  const prefix4 = Number.parseInt(digits.slice(0, 4), 10);
  if (prefix4 >= 2200 && prefix4 <= 2204) return "mir";
  if (prefix4 >= 2221 && prefix4 <= 2720) return "mastercard";
  if (digits.startsWith("4")) return "visa";
  const prefix2 = Number.parseInt(digits.slice(0, 2), 10);
  if (prefix2 >= 51 && prefix2 <= 55) return "mastercard";
  if (prefix2 === 62) return "union_pay";
  return "unknown";
}

export function paymentSystemLabel(ps: PaymentSystemType): string {
  switch (ps) {
    case "mir":
      return "МИР";
    case "visa":
      return "Visa";
    case "mastercard":
      return "Mastercard";
    case "union_pay":
      return "UnionPay";
    default:
      return "Карта";
  }
}

export function luhnCheckClient(digits: string): boolean {
  if (!/^\d+$/.test(digits)) return false;
  let sum = 0;
  let doubleDigit = false;
  for (let i = digits.length - 1; i >= 0; i--) {
    let d = Number.parseInt(digits[i], 10);
    if (doubleDigit) {
      d *= 2;
      if (d > 9) d -= 9;
    }
    sum += d;
    doubleDigit = !doubleDigit;
  }
  return sum % 10 === 0;
}

export function validateCardClient(raw: string): {
  valid: boolean;
  normalized: string;
  formatted: string;
  paymentSystem: PaymentSystemType;
  error?: string;
} {
  const trimmed = raw.trim();
  if (!trimmed) {
    return { valid: false, normalized: "", formatted: "", paymentSystem: "unknown" };
  }
  if (/[^\d\s-]/.test(trimmed)) {
    return {
      valid: false,
      normalized: "",
      formatted: "",
      paymentSystem: "unknown",
      error: "Введите только цифры номера карты",
    };
  }
  const normalized = trimmed.replace(/[\s-]/g, "");
  if (normalized.length < 16 || normalized.length > 19) {
    return {
      valid: false,
      normalized,
      formatted: formatCardGroupsClient(normalized),
      paymentSystem: detectPaymentSystemClient(normalized),
      error: `Проверьте номер карты: сейчас ${normalized.length} цифр (обычно 16–19)`,
    };
  }
  if (!luhnCheckClient(normalized)) {
    return {
      valid: false,
      normalized,
      formatted: formatCardGroupsClient(normalized),
      paymentSystem: detectPaymentSystemClient(normalized),
      error: "Проверьте точность номера карты — возможно, допущена опечатка",
    };
  }
  return {
    valid: true,
    normalized,
    formatted: formatCardGroupsClient(normalized),
    paymentSystem: detectPaymentSystemClient(normalized),
  };
}
