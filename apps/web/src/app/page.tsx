import Link from "next/link";
import { CommentDemo } from "@/components/CommentDemo";
import { FloatingOrbNav } from "@/components/FloatingOrbNav";
import { SiteFooter } from "@/components/SiteFooter";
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

const CAPABILITIES = [
  {
    name: "Прямой перевод без комиссии",
    detail:
      "Зритель отправляет перевод сразу на вашу банковскую карту из своего банка — сервис не касается денег и не удерживает процент.",
  },
  {
    name: "Приватный QR для телефона",
    detail:
      "Камера телефона открывает мобильный экран с готовыми кнопками копирования карты и комментария. Текст доната остаётся только в браузере.",
  },
  {
    name: "Клиент для Windows и OBS",
    detail:
      "Приложение отслеживает входящие переводы в защищённом окне, запускает AlertBox с озвучкой и целями в OBS и шлёт уведомления в DonationAlerts.",
  },
  {
    name: "Открытый код и свой сервер",
    detail:
      "Поднимите копию DiDonate на собственном домене и VPS через Docker Compose или используйте наш сайт — исходный код полностью открыт на GitHub.",
  },
];

const WORKFLOW = [
  {
    step: "Войдите через Twitch и добавьте карту",
    text: "Укажите карты на сайте или выберите локальное хранение в приложении для Windows — без ввода срока действия и CVV.",
  },
  {
    step: "Разместите ссылку под стримом",
    text: "Зрители открывают страницу вида /u/никнейм, выбирают банк и копируют карту вместе с собранным комментарием.",
  },
  {
    step: "Принимайте алерты в OBS",
    text: "Запущенное приложение ловит новые поступления в банке, выводит виджеты на экран стрима и читает сообщения голосом.",
  },
];

export default async function HomePage() {
  const banks = await loadBanksFromApi();

  return (
    <>
      <FloatingOrbNav active="home" />

      <main className="mx-auto w-full max-w-6xl flex-1 px-4 pb-12 pt-20 sm:px-5 sm:pb-14 sm:pt-28">
        {/* Hero */}
        <section className="mb-12 grid items-start gap-7 sm:mb-16 sm:gap-8 lg:grid-cols-12 lg:gap-10">
          <div className="min-w-0 lg:col-span-5 lg:pt-2">
            <div className="mb-4 flex items-center gap-3 sm:mb-5 sm:gap-3.5">
              <img
                src="/logo.png"
                alt="DiDonate"
                className="h-12 w-12 rounded-2xl border border-[var(--border-strong)] sm:h-14 sm:w-14"
              />
              <span className="font-display text-xl font-bold tracking-tight text-[var(--ink-primary)] sm:text-2xl">
                DiDonate
              </span>
            </div>

            <h1 className="font-display text-3xl font-bold leading-[1.08] text-[var(--ink-primary)] sm:text-[2.85rem]">
              Прямые донаты на карту без комиссий
            </h1>

            <p className="mt-3.5 max-w-[44ch] text-sm leading-relaxed text-[var(--ink-secondary)] sm:mt-4 sm:text-base">
              Зрители переводят напрямую на вашу карту, а приложение для Windows отслеживает
              поступления и запускает алерты в OBS.
            </p>

            <div className="mt-6 flex flex-col gap-3 sm:mt-7 sm:flex-row sm:flex-wrap sm:items-center">
              <a href="/api/v1/auth/twitch" className="btn-primary w-full px-5 py-3 text-sm sm:w-auto">
                Создать страницу через Twitch
              </a>
              <Link href="/faq" className="btn-secondary w-full px-5 py-3 text-sm sm:w-auto">
                Вопросы и безопасность
              </Link>
            </div>
          </div>

          <div className="min-w-0 lg:col-span-7">
            <CommentDemo banks={banks} />
          </div>
        </section>

        {/* Ruled Capability Specification */}
        <section className="mb-12 sm:mb-16">
          <h2 className="font-display mb-5 text-xl font-bold text-[var(--ink-primary)] sm:text-2xl">
            Что внутри системы
          </h2>

          <div className="grid gap-x-10 border-t border-[var(--border-subtle)] md:grid-cols-2">
            {CAPABILITIES.map((item) => (
              <div
                key={item.name}
                className="border-b border-[var(--border-subtle)] py-5"
              >
                <h3 className="font-display text-base font-semibold text-[var(--ink-primary)]">
                  {item.name}
                </h3>
                <p className="mt-1.5 max-w-[60ch] text-sm leading-relaxed text-[var(--ink-secondary)]">
                  {item.detail}
                </p>
              </div>
            ))}
          </div>
        </section>

        {/* Three-step editorial flow */}
        <section className="mb-12 sm:mb-16">
          <h2 className="font-display mb-5 text-xl font-bold text-[var(--ink-primary)] sm:text-2xl">
            Как запустить на своём стриме
          </h2>

          <div className="grid gap-6 border-t border-[var(--border-subtle)] pt-6 md:grid-cols-3">
            {WORKFLOW.map((item) => (
              <div key={item.step} className="min-w-0">
                <h3 className="font-display text-base font-semibold text-[var(--ink-primary)]">
                  {item.step}
                </h3>
                <p className="mt-2 text-sm leading-relaxed text-[var(--ink-secondary)]">
                  {item.text}
                </p>
              </div>
            ))}
          </div>
        </section>

        {/* FAQ & Self-Host Callout */}
        <section className="surface flex flex-col justify-between gap-6 p-5 sm:flex-row sm:items-center sm:p-9">
          <div className="max-w-2xl">
            <h2 className="font-display text-xl font-bold text-[var(--ink-primary)] sm:text-2xl">
              Прозрачное хранение данных и свой сервер
            </h2>
            <p className="mt-2 text-sm leading-relaxed text-[var(--ink-secondary)]">
              В разделе F.A.Q. разобрано, какие данные хранятся на сервере, как устроен безопасный
              мониторинг банков на вашем ПК и как развернуть DiDonate на собственном домене.
            </p>
          </div>

          <div className="flex w-full flex-col gap-3 sm:w-auto sm:flex-row sm:flex-wrap">
            <Link href="/faq" className="btn-primary w-full px-5 py-3 text-sm sm:w-auto">
              Открыть F.A.Q.
            </Link>
            <a
              href="https://github.com/MjKey/DiDonate"
              target="_blank"
              rel="noopener noreferrer"
              className="btn-secondary w-full px-5 py-3 text-sm sm:w-auto"
            >
              Исходный код
            </a>
          </div>
        </section>
      </main>

      <SiteFooter banksCount={banks.length} />
    </>
  );
}
