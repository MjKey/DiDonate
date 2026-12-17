import Link from "next/link";
import { CommentDemo } from "@/components/CommentDemo";
import { HeroCardShowcase } from "@/components/HeroCardShowcase";
import { SiteFooter } from "@/components/SiteFooter";
import { SiteHeader } from "@/components/SiteHeader";
import { SpotlightCard } from "@/components/SpotlightCard";
import { BankOption, FALLBACK_BANKS } from "@/lib/comment";

export const dynamic = "force-dynamic";

async function loadBanksFromApi(): Promise<BankOption[]> {
  const apiBase = process.env.INTERNAL_API_URL ?? "http://127.0.0.1:3111";
  try {
    const res = await fetch(`${apiBase}/api/v1/banks`, {
      cache: "no-store",
      signal: AbortSignal.timeout(2000),
    });
    if (!res.ok) return FALLBACK_BANKS;
    const data = (await res.json()) as { banks?: BankOption[] };
    if (Array.isArray(data.banks) && data.banks.length > 0) {
      return data.banks;
    }
  } catch {
    // Fallback keeps SSR resilient when API is temporarily unavailable.
  }
  return FALLBACK_BANKS;
}

const FEATURES = [
  {
    accent: "from-[#ff9a76] to-[#f43f8e]",
    tag: "0% комиссии",
    title: "Деньги сразу на вашей карте",
    desc: "Зритель переводит напрямую по номеру карты со своего банка — без холдов, выводов и процентов посредникам.",
  },
  {
    accent: "from-[#f43f8e] to-[#8b5cf6]",
    tag: "Удобный QR",
    title: "Оплата с телефона в два касания",
    desc: "Навёл камеру — открылась страница с кнопками копирования карты и комментария. Данные доната остаются у зрителя.",
  },
  {
    accent: "from-[#8b5cf6] to-[#ff9a76]",
    tag: "Для OBS и стримов",
    title: "Алерты, TTS, цели и DonationAlerts",
    desc: "Лёгкое приложение для Windows следит за входящими переводами, запускает алерты в OBS и при желании шлёт их в DA.",
  },
  {
    accent: "from-[#ffbfa3] to-[#f43f8e]",
    tag: "Открытый код",
    title: "Можно поднять на своём сайте",
    desc: "Весь проект открыт на GitHub: разверните сервер на собственном домене и подключите к нему десктопный клиент.",
  },
];

const STEPS = [
  {
    num: "01",
    title: "Создайте страницу через Twitch",
    desc: "Войдите в пару кликов, укажите карту для приёма донатов и выберите режим хранения — на сайте или только у себя на ПК.",
  },
  {
    num: "02",
    title: "Поделитесь ссылкой под стримом",
    desc: "Зрители выбирают удобный банк, пишут ник и сообщение, а затем копируют готовые реквизиты или сканируют QR с телефона.",
  },
  {
    num: "03",
    title: "Запустите приложение в фоне",
    desc: "Десктопный клиент ловит новые поступления, показывает красивый AlertBox в OBS, читает сообщения голосом и обновляет цели.",
  },
];

export default async function HomePage() {
  const banks = await loadBanksFromApi();

  return (
    <>
      <SiteHeader active="home" />

      <main className="mx-auto w-full max-w-6xl flex-1 px-5 py-10 sm:py-14">
        {/* Hero */}
        <section className="mb-14 grid items-center gap-10 lg:grid-cols-12">
          <div className="lg:col-span-7">
            <div className="mb-5 inline-flex items-center gap-2.5 rounded-full border border-white/15 bg-white/5 px-4 py-1.5 text-xs font-medium text-white/80 backdrop-blur-md">
              <span className="h-2 w-2 rounded-full bg-gradient-to-r from-[#ff9a76] to-[#f43f8e]" />
              <span>Прямые переводы · Без комиссий и задержек</span>
            </div>

            <h1 className="text-4xl font-extrabold leading-[1.08] tracking-tight text-white sm:text-5xl lg:text-6xl">
              Донаты напрямую{" "}
              <span className="text-brand-gradient block sm:inline">на вашу карту</span>
            </h1>

            <p className="mt-5 max-w-2xl text-base leading-relaxed text-white/70 sm:text-lg">
              DiDonate убирает посредников: зрители отправляют перевод сразу вам, а лёгкое
              приложение для Windows отслеживает поступления и мгновенно показывает алерты в OBS.
            </p>

            <div className="mt-7 flex flex-wrap items-center gap-3.5">
              <a
                href="/api/v1/auth/twitch"
                className="btn-brand rounded-2xl px-6 py-3.5 text-sm font-bold"
              >
                Создать страницу через Twitch
              </a>
              <Link
                href="/dashboard"
                className="rounded-2xl border border-white/15 bg-white/5 px-5 py-3.5 text-sm font-semibold text-white/90 backdrop-blur-md transition hover:border-[#f43f8e]/50 hover:bg-white/10"
              >
                Личный кабинет
              </Link>
              <Link
                href="/faq"
                className="rounded-2xl px-4 py-3.5 text-sm font-semibold text-[#ffbfa3] transition hover:text-white"
              >
                F.A.Q. и безопасность →
              </Link>
            </div>
          </div>

          <div className="lg:col-span-5">
            <HeroCardShowcase />
          </div>
        </section>

        {/* Bento Feature Cards */}
        <section className="mb-14 grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
          {FEATURES.map((item) => (
            <SpotlightCard key={item.title} className="p-6">
              <div
                className={`inline-block rounded-full bg-gradient-to-r ${item.accent} px-3 py-1 text-[11px] font-bold text-white shadow-sm`}
              >
                {item.tag}
              </div>
              <h2 className="mt-4 text-base font-bold text-white">{item.title}</h2>
              <p className="mt-2 text-xs leading-relaxed text-white/65">{item.desc}</p>
            </SpotlightCard>
          ))}
        </section>

        {/* 3-Step Flow */}
        <section className="mb-14">
          <div className="mb-6 flex flex-wrap items-end justify-between gap-3">
            <div>
              <h2 className="text-2xl font-bold text-white sm:text-3xl">Как это работает</h2>
              <p className="mt-1 text-sm text-white/60">
                От регистрации до первого алерта на стриме — всего три шага
              </p>
            </div>
            <Link
              href="/faq"
              className="text-xs font-semibold text-[#ffbfa3] transition hover:text-white sm:text-sm"
            >
              Подробнее о данных и своём сервере →
            </Link>
          </div>

          <div className="grid gap-4 md:grid-cols-3">
            {STEPS.map((step) => (
              <SpotlightCard key={step.num} className="p-6">
                <div className="text-brand-gradient font-mono text-2xl font-extrabold">
                  {step.num}
                </div>
                <h3 className="mt-3 text-base font-bold text-white">{step.title}</h3>
                <p className="mt-2 text-sm leading-relaxed text-white/65">{step.desc}</p>
              </SpotlightCard>
            ))}
          </div>
        </section>

        {/* Interactive Comment Demo */}
        <section className="mb-14">
          <CommentDemo banks={banks} />
        </section>

        {/* FAQ CTA Banner */}
        <section className="glass-card relative overflow-hidden rounded-3xl p-7 sm:p-9">
          <div
            aria-hidden="true"
            className="pointer-events-none absolute -right-16 -top-16 h-56 w-56 rounded-full bg-gradient-to-br from-[#ff9a76]/20 via-[#f43f8e]/20 to-[#8b5cf6]/20 blur-3xl"
          />
          <div className="relative z-10 flex flex-wrap items-center justify-between gap-6">
            <div className="max-w-2xl">
              <div className="text-xs font-semibold uppercase tracking-wider text-[#ffbfa3]">
                Частые вопросы
              </div>
              <h2 className="mt-1.5 text-xl font-bold text-white sm:text-2xl">
                Как хранятся данные, как работает мониторинг банков и как поставить на свой сайт?
              </h2>
              <p className="mt-2 text-sm leading-relaxed text-white/65">
                В разделе F.A.Q. мы подробно разобрали, что именно хранит сервер, почему банковские
                сессии не покидают ваш компьютер и как развернуть копию DiDonate на своём домене.
              </p>
            </div>
            <Link
              href="/faq"
              className="btn-brand shrink-0 rounded-2xl px-6 py-3.5 text-sm font-bold"
            >
              Открыть F.A.Q.
            </Link>
          </div>
        </section>
      </main>

      <SiteFooter banksCount={banks.length} />
    </>
  );
}
