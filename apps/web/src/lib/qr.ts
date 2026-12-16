import QRCode from "qrcode";

export interface DonateHashPayload {
  bankId?: string;
  nick?: string;
  msg?: string;
  amount?: string;
}

export interface ParsedDonateHash extends DonateHashPayload {
  isMobileQr: boolean;
}

export function buildDonateHash(payload: DonateHashPayload): string {
  const params = new URLSearchParams();
  params.set("v", "1");
  if (payload.bankId) params.set("b", payload.bankId);
  if (payload.nick?.trim()) params.set("n", payload.nick.trim());
  if (payload.msg?.trim()) params.set("m", payload.msg.trim());
  if (payload.amount?.trim()) params.set("a", payload.amount.trim());
  return `#${params.toString()}`;
}

export function parseDonateHash(hash: string): ParsedDonateHash {
  const raw = hash.startsWith("#") ? hash.slice(1) : hash;
  if (!raw) {
    return { isMobileQr: false };
  }
  const params = new URLSearchParams(raw);
  const v = params.get("v");
  if (v !== "1") {
    return { isMobileQr: false };
  }
  return {
    isMobileQr: true,
    bankId: params.get("b") ?? undefined,
    nick: params.get("n") ?? undefined,
    msg: params.get("m") ?? undefined,
    amount: params.get("a") ?? undefined,
  };
}

export async function generateQrDataUrl(fullUrl: string): Promise<string> {
  const errorCorrectionLevel = fullUrl.length > 220 ? "L" : "M";
  return QRCode.toDataURL(fullUrl, {
    errorCorrectionLevel,
    margin: 2,
    width: 240,
    color: {
      dark: "#0f172a",
      light: "#ffffff",
    },
  });
}
