export type CardStorageMode = "server" | "app_only";

export interface UserProfile {
  id: string;
  twitch_login: string;
  display_name: string;
  avatar_url: string | null;
  slug: string;
  card_storage_mode: CardStorageMode | null;
  created_at: string;
}

export interface DonationPageTheme {
  preset?: string;
  accent?: string;
}

export interface DonationPageConfig {
  title: string;
  description: string;
  theme_json: DonationPageTheme;
  comment_prefix: string;
  min_amount_hint: number | null;
  preset_amounts_json: number[];
  max_nick_len: number;
  max_msg_len: number;
  is_published: boolean;
  updated_at: string;
}

export type PaymentSystemType = "mir" | "visa" | "mastercard" | "union_pay" | "unknown";

export interface CabinetPaymentMethod {
  id: string;
  bank_code: string;
  bank_name: string;
  short_name: string;
  accent_color: string;
  max_comment_length: number;
  custom_bank_name: string | null;
  card_number: string;
  formatted_card: string;
  masked_card: string;
  payment_system: PaymentSystemType;
  recipient_name: string | null;
  is_enabled: boolean;
  sort_order: number;
  created_at: string;
}

export interface MeResponse {
  user: UserProfile;
  page: DonationPageConfig;
  payment_methods: CabinetPaymentMethod[];
}

export interface PublicStreamer {
  twitch_login: string;
  display_name: string;
  avatar_url: string | null;
  slug: string;
}

export interface PublicPageSettings {
  title: string;
  description: string;
  theme_json: DonationPageTheme;
  comment_prefix: string;
  min_amount_hint: number | null;
  preset_amounts_json: number[];
  max_nick_len: number;
  max_msg_len: number;
}

export interface PublicPaymentMethod {
  id: string;
  bank_code: string;
  bank_name: string;
  short_name: string;
  accent_color: string;
  max_comment_length: number;
  supports_interbank_comment: boolean;
  card_number: string;
  formatted_card: string;
  payment_system: PaymentSystemType;
  recipient_name: string | null;
}

export interface PublicPageResponse {
  streamer: PublicStreamer;
  page: PublicPageSettings;
  online: boolean;
  payment_methods: PublicPaymentMethod[];
}

export interface AuditLogEntry {
  id: number;
  action: string;
  meta_json: Record<string, unknown>;
  created_at: string;
}
