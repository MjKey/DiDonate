import type { Metadata } from "next";
import Link from "next/link";
import { FaqAccordion } from "@/components/FaqAccordion";
import { FloatingOrbNav } from "@/components/FloatingOrbNav";
import { SiteFooter } from "@/components/SiteFooter";

export const metadata: Metadata = {
  title: "F.A.Q. и безопасность — DiDonate",
  description:
    "Ответы на частые вопросы о DiDonate: размещение на своём сервере, какие данные хранятся и как безопасно работает мониторинг банков в приложении.",
};

export default function FaqPage() {
  return (
    <>
      <FloatingOrbNav active="faq" />

      <main className="mx-auto w-full max-w-4xl flex-1 px-4 pb-12 pt-20 sm:px-5 sm:pb-14 sm:pt-28">
        <section className="mb-8 sm:mb-10">
          <h1 className="font-display text-2xl font-bold text-[var(--ink-primary)] sm:text-4xl">
            Частые вопросы и безопасность
          </h1>
          <p className="mt-3 max-w-[65ch] text-sm leading-relaxed text-[var(--ink-secondary)] sm:text-base">
            Подробно разбираем, как развернуть сервис на своём сайте, какие данные вообще попадают
            на сервер и как устроен безопасный мониторинг банковских сайтов на вашем компьютере.
          </p>
        </section>

        {/* Ruled Data Storage Comparison */}
        <section className="surface mb-10 grid divide-y divide-[var(--border-subtle)] sm:mb-12 md:grid-cols-2 md:divide-x md:divide-y-0">
          <div className="p-5 sm:p-6">
            <h2 className="font-display text-base font-bold text-[var(--ink-primary)]">
              На сервере сайта
            </h2>
            <p className="mt-1 text-xs text-[var(--ink-muted)]">
              Минимум данных для работы публичной страницы
            </p>
            <ul className="mt-4 space-y-2 text-sm text-[var(--ink-secondary)]">
              <li>• Профиль Twitch (логин, отображаемое имя, аватар)</li>
              <li>• Настройки страницы (slug, заголовок, приветствие, тема)</li>
              <li>• Номера карт только в режиме «На сервере» (без CVV и срока)</li>
              <li>• Активные сессии авторизации</li>
            </ul>
          </div>

          <div className="p-5 sm:p-6">
            <h2 className="font-display text-base font-bold text-[var(--ink-primary)]">
              Только на вашем компьютере
            </h2>
            <p className="mt-1 text-xs font-medium text-[var(--ok)]">
              Никогда не отправляется на сервер DiDonate
            </p>
            <ul className="mt-4 space-y-2 text-sm text-[var(--ink-secondary)]">
              <li>• Вход в онлайн-банки, их cookies и сессии</li>
              <li>• Балансы счетов и история операций</li>
              <li>• Суммы переводов и тексты сообщений от зрителей</li>
              <li>• Медиафайлы для OBS, озвучка TTS и токены интеграций</li>
            </ul>
          </div>
        </section>

        <section className="mb-12">
          <FaqAccordion />
        </section>

        <section className="surface flex flex-col justify-between gap-5 p-5 sm:flex-row sm:items-center sm:p-9">
          <div className="max-w-xl">
            <h2 className="font-display text-lg font-bold text-[var(--ink-primary)] sm:text-xl">
              Хотите поднять DiDonate на своём домене?
            </h2>
            <p className="mt-1.5 text-sm leading-relaxed text-[var(--ink-secondary)]">
              В репозитории есть готовый Docker Compose, конфигурация Nginx и подробная инструкция
              для автономного развёртывания.
            </p>
          </div>
          <div className="flex w-full flex-col gap-3 sm:w-auto sm:flex-row sm:flex-wrap">
            <a
              href="https://github.com/MjKey/DiDonate"
              target="_blank"
              rel="noopener noreferrer"
              className="btn-primary w-full px-5 py-2.5 text-sm sm:w-auto"
            >
              Открыть GitHub
            </a>
            <Link href="/" className="btn-secondary w-full px-5 py-2.5 text-sm sm:w-auto">
              На главную
            </Link>
          </div>
        </section>
      </main>

      <SiteFooter />
    </>
  );
}
