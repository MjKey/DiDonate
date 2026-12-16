import { CommentDemo } from "@/components/CommentDemo";
import { HeaderAuthButton } from "@/components/HeaderAuthButton";
import { BankOption, FALLBACK_BANKS } from "@/lib/comment";

export const dynamic = "force-dynamic";

async function loadBanksFromApi(): Promise<{ banks: BankOption[]; apiConnected: boolean }> {
  const apiBase = process.env.INTERNAL_API_URL ?? "http://127.0.0.1:3111";
  try {
    const res = await fetch(`${apiBase}/api/v1/banks`, {
      cache: "no-store",
      signal: AbortSignal.timeout(2000),
    });
    if (!res.ok) {
      return { banks: FALLBACK_BANKS, apiConnected: false };
    }
    const data = (await res.json()) as { banks?: BankOption[] };
    if (Array.isArray(data.banks) && data.banks.length > 0) {
      return { banks: data.banks, apiConnected: true };
    }
  } catch {
    // Fallback keeps SSR resilient when API is offline.
  }
  return { banks: FALLBACK_BANKS, apiConnected: false };
}

export default async function HomePage() {
  const { banks, apiConnected } = await loadBanksFromApi();

  return (
    <main className="mx-auto max-w-5xl px-5 py-12">
      <div className="mb-8 flex flex-wrap items-center justify-between gap-3">
        <div className="inline-flex items-center gap-2 rounded-full border border-emerald-500/30 bg-emerald-500/10 px-3.5 py-1 text-xs font-medium text-emerald-300">
          <span className="h-2 w-2 rounded-full bg-emerald-400" />
          Фаза 1 активна · {apiConnected ? "Веб-платформа и API онлайн" : "Автономный режим"}
        </div>
        <div className="flex flex-wrap items-center gap-3 text-sm">
          <a
            href="https://github.com/MjKey/DiDonate"
            target="_blank"
            rel="noopener noreferrer"
            className="rounded-xl border border-slate-700 bg-slate-900 px-3.5 py-1.5 text-slate-200 transition hover:border-slate-500"
          >
            GitHub
          </a>
          <a
            href="https://github.com/MjKey/DiDonate/actions"
            target="_blank"
            rel="noopener noreferrer"
            className="rounded-xl border border-slate-700 bg-slate-900 px-3.5 py-1.5 text-slate-200 transition hover:border-slate-500"
          >
            Скачать приложение
          </a>
          <HeaderAuthButton />
        </div>
      </div>

      <section className="mb-10 rounded-3xl border border-slate-800 bg-gradient-to-br from-slate-900 via-slate-900/95 to-indigo-950/40 p-8 shadow-2xl">
        <h1 className="mb-3 bg-gradient-to-r from-white via-violet-200 to-cyan-200 bg-clip-text text-4xl font-bold tracking-tight text-transparent sm:text-5xl">
          DiDonate
        </h1>
        <p className="max-w-2xl text-base leading-relaxed text-slate-300 sm:text-lg">
          Прямые донаты стримерам по номеру банковской карты без комиссий посредников.
          Приватный QR-код на телефоне, локальный парсинг банков в Rust-приложении,
          настраиваемые OBS-виджеты и мост в DonationAlerts.
        </p>

        <div className="mt-6 flex flex-wrap gap-3">
          <a
            href="/api/v1/auth/twitch"
            className="rounded-xl bg-violet-600 px-5 py-3 text-sm font-semibold text-white shadow-lg shadow-violet-600/25 transition hover:bg-violet-500"
          >
            Войти через Twitch и создать страницу
          </a>
          <a
            href="/dashboard"
            className="rounded-xl border border-slate-700 bg-slate-950/60 px-5 py-3 text-sm font-semibold text-slate-200 transition hover:border-slate-500"
          >
            Перейти в личный кабинет
          </a>
        </div>

        <div className="mt-7 grid gap-3 sm:grid-cols-4">
          {[
            { title: "0% комиссии", desc: "Деньги идут сразу на карту" },
            { title: "Zero-Knowledge", desc: "Сервер не видит тексты и банки" },
            { title: "Stream-Safe", desc: "Защита от захвата экрана в OBS" },
            { title: "Rust + Tauri v2", desc: "Лёгкий клиент, TTS и алерты" },
          ].map((item) => (
            <div
              key={item.title}
              className="rounded-2xl border border-slate-800/90 bg-slate-950/60 p-4"
            >
              <div className="text-sm font-semibold text-white">{item.title}</div>
              <div className="mt-1 text-xs text-slate-400">{item.desc}</div>
            </div>
          ))}
        </div>
      </section>

      <CommentDemo banks={banks} />

      <footer className="mt-10 flex flex-wrap items-center justify-between gap-2 border-t border-slate-800/80 pt-6 text-xs text-slate-500">
        <span>DiDonate · di.mjkey.ru · Поддерживаемых банков в ядре: {banks.length}</span>
        <span>Twitch OAuth + Личный кабинет + Приватный QR (#hash)</span>
      </footer>
    </main>
  );
}
