import type { Metadata, Viewport } from "next";
import { InteractiveWallpaper } from "@/components/InteractiveWallpaper";
import "./globals.css";

export const metadata: Metadata = {
  title: "DiDonate - Прямые донаты по номеру карты без комиссий",
  description:
    "Платформа и приложение для стримеров: прямые переводы сразу на карту, приватный QR-код, алерты в OBS и отправка уведомлений в DonationAlerts.",
};

export const viewport: Viewport = {
  themeColor: "#08060f",
};

export default function RootLayout({
  children,
}: Readonly<{
  children: React.ReactNode;
}>) {
  return (
    <html lang="ru">
      <body className="min-h-screen antialiased">
        <InteractiveWallpaper />
        <div className="relative z-10 flex min-h-screen flex-col">{children}</div>
      </body>
    </html>
  );
}
