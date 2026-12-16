import type { Metadata } from "next";
import "./globals.css";

export const metadata: Metadata = {
  title: "DiDonate — Прямые донаты по номеру карты без комиссий",
  description:
    "Сервис и Rust-приложение для стримеров: прямые переводы на карту, приватный QR-код, OBS-виджеты и интеграция DonationAlerts.",
};

export default function RootLayout({
  children,
}: Readonly<{
  children: React.ReactNode;
}>) {
  return (
    <html lang="ru">
      <body className="min-h-screen antialiased">{children}</body>
    </html>
  );
}
