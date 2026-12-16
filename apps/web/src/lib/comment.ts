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
