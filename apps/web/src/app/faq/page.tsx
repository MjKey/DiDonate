import type { Metadata } from "next";
import Link from "next/link";
import { FaqAccordion } from "@/components/FaqAccordion";
import { SiteFooter } from "@/components/SiteFooter";
import { SiteHeader } from "@/components/SiteHeader";
import { SpotlightCard } from "@/components/SpotlightCard";

export const metadata: Metadata = {
  title: "F.A.Q. и безопасность — DiDonate",
  description:
    "Ответы на частые вопросы о DiDonate: размещение на своём сервере, какие данные хранятся и как безопасно работает мониторинг банков в приложении.",
};

export default function FaqPage() {
  return (
    <>
      <SiteHeader active="faq" />

      <main className="mx-auto w-full max-w-5xl flex-1 px-5 py-10 sm:py-14">
        <section className="mb-10">
          <div className="mb-3 inline-flex items-center gap-2 rounded-full border border-white/15 bg-white/5 px-3.5 py-1 text-xs font-medium text-[#ffbfa3]">
            F.A.Q. · Прозрачность и безопасность
          </div>
          <h1 className="text-3xl font-extrabold tracking-tight text-white sm:text-4xl">
            Вопросы и ответы о{" "}
            <span className="text-brand-gradient">DiDonate</span>
          </h1>
          <p className="mt-3 max-w-2xl text-sm leading-relaxed text-white/70 sm:text-base">
            Разбираем всё простым языком: как развернуть сервис на своём сайте, какие данные вообще
            попадают на сервер и как устроен безопасный мониторинг банковских сайтов на вашем ПК.
          </p>
        </section>

        {/* Data Comparison Summary */}
        <section className="mb-10 grid gap-4 md:grid-cols-2">
          <SpotlightCard className="p-6">
            <div className="inline-block rounded-full border border-[#a78bfa]/35 bg-[#8b5cf6]/15 px-3 py-1 text-xs font-semibold text-[#c4b5fd]">
              На сервере сайта
            </div>
            <h2 className="mt-3 text-lg font-bold text-white">Минимум для работы страницы</h2>
            <ul className="mt-3 space-y-2 text-sm text-white/75">
              <li>• Профиль Twitch (логин, отображаемое имя, аватар)</li>
              <li>• Настройки публичной страницы (slug, заголовок, тема)</li>
              <li>• Номера карт (только в режиме «На сервере», без CVV и срока)</li>
              <li>• Активные сессии входа</li>
            </ul>
          </SpotlightCard>

          <SpotlightCard className="p-6">
            <div className="inline-block rounded-full border border-[#34d399]/35 bg-[#34d399]/15 px-3 py-1 text-xs font-semibold text-[#6ee7b7]">
              Только на вашем ПК
            </div>
            <h2 className="mt-3 text-lg font-bold text-white">Остаётся локально в приложении</h2>
            <ul className="mt-3 space-y-2 text-sm text-white/75">
              <li>• Вход в онлайн-банки, их cookies и сессии</li>
              <li>• Балансы счетов и история операций</li>
              <li>• Суммы и тексты сообщений от донатеров</li>
              <li>• Ссылки и медиа для OBS, озвучка TTS, токены интеграций</li>
            </ul>
          </SpotlightCard>
        </section>

        {/* Interactive Accordion */}
        <section className="mb-12">
          <FaqAccordion />
        </section>

        {/* Self-host & GitHub card */}
        <section className="glass-card rounded-3xl p-6 sm:p-8">
          <div className="flex flex-wrap items-center justify-between gap-5">
            <div className="max-w-2xl">
              <h2 className="text-xl font-bold text-white">Хотите поднять на своём сервере?</h2>
              <p className="mt-2 text-sm leading-relaxed text-white/70">
                Репозиторий включает Docker Compose, инструкции по развёртыванию за Nginx и исходный
                код всех компонентов. Можно использовать наш хостинг или полностью автономно
                развернуть свой.
              </p>
            </div>
            <div className="flex flex-wrap gap-3">
              <a
                href="https://github.com/MjKey/DiDonate"
                target="_blank"
                rel="noopener noreferrer"
                className="btn-brand rounded-xl px-5 py-2.5 text-sm font-semibold"
              >
                Открыть GitHub
              </a>
              <Link
                href="/"
                className="rounded-xl border border-white/15 bg-white/5 px-5 py-2.5 text-sm font-semibold text-white/85 transition hover:border-[#f43f8e]/50 hover:bg-white/10"
              >
                На главную
              </Link>
            </div>
          </div>
        </section>
      </main>

      <SiteFooter />
    </>
  );
}
