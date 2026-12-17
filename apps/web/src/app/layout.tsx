import type { Metadata, Viewport } from "next";
import { Golos_Text, JetBrains_Mono, Onest } from "next/font/google";
import { StudioAmbient } from "@/components/StudioAmbient";
import "./globals.css";

const onest = Onest({
  subsets: ["cyrillic", "latin"],
  weight: ["500", "600", "700"],
  variable: "--font-display",
  display: "swap",
});

const golos = Golos_Text({
  subsets: ["cyrillic", "latin"],
  weight: ["400", "500", "600"],
  variable: "--font-body",
  display: "swap",
});

const jetbrainsMono = JetBrains_Mono({
  subsets: ["cyrillic", "latin"],
  weight: ["400", "500", "600"],
  variable: "--font-mono",
  display: "swap",
});

export const metadata: Metadata = {
  title: "DiDonate — Прямые донаты по номеру карты без комиссий",
  description:
    "Платформа и приложение для стримеров: прямые переводы сразу на карту, приватный QR-код, алерты в OBS и отправка уведомлений в DonationAlerts.",
};

export const viewport: Viewport = {
  themeColor: "#121014",
};

export default function RootLayout({
  children,
}: Readonly<{
  children: React.ReactNode;
}>) {
  return (
    <html
      lang="ru"
      className={`${onest.variable} ${golos.variable} ${jetbrainsMono.variable}`}
    >
      <body className="min-h-screen antialiased">
        <StudioAmbient />
        <div className="relative z-10 flex min-h-screen flex-col">{children}</div>
      </body>
    </html>
  );
}
