"use client";

import { useState } from "react";
import { SpotlightCard } from "@/components/SpotlightCard";

export type FaqCategory = "all" | "selfhost" | "data" | "banks" | "general";

export interface FaqItem {
  id: string;
  category: Exclude<FaqCategory, "all">;
  categoryLabel: string;
  question: string;
  answer: string[];
}

const CATEGORIES: { id: FaqCategory; label: string }[] = [
  { id: "all", label: "Все вопросы" },
  { id: "selfhost", label: "Свой сервер" },
  { id: "data", label: "Какие данные хранятся" },
  { id: "banks", label: "Безопасность банков" },
  { id: "general", label: "Донаты и OBS" },
];

const FAQ_ITEMS: FaqItem[] = [
  {
    id: "selfhost-site",
    category: "selfhost",
    categoryLabel: "Свой сервер",
    question: "Можно ли разместить DiDonate на своём сайте и сервере?",
    answer: [
      "Да. Весь исходный код DiDonate — веб-платформы, API-сервера и десктопного приложения — полностью открыт на GitHub.",
      "Вы можете развернуть собственную копию на своём VPS или домене с помощью готового Docker Compose (PostgreSQL + API на Rust + веб-сайт на Next.js), прописать свои Twitch OAuth-ключи и полностью контролировать инфраструктуру.",
      "Чтобы десктопное приложение работало с вашим доменом вместо di.mjkey.ru, достаточно указать адрес вашего сайта в переменной окружения DIDONATE_API_URL или собрать клиент со своим URL по умолчанию.",
    ],
  },
  {
    id: "what-data-stored",
    category: "data",
    categoryLabel: "Данные и хранение",
    question: "Какие данные хранит сервер, а что остаётся только на моём ПК?",
    answer: [
      "На сервере хранится только минимум, необходимый для работы вашей публичной донат-страницы: профиль Twitch (логин, имя, аватар), короткая ссылка (slug), оформление страницы, активные сессии и — только если вы выбрали режим «На сервере» — номера ваших карт без срока действия и CVV.",
      "Сервер никогда не получает и не хранит ваши пароли от банков, СМС-коды, баланс счетов, историю операций, тексты сообщений от донатеров, суммы донатов, а также ваши картинки, звуки и цели для OBS.",
      "Когда зритель заполняет ник и сообщение и открывает QR-код на телефоне, эти данные передаются через локальный фрагмент ссылки прямо в браузере и тоже не сохраняются в базе сервера.",
    ],
  },
  {
    id: "storage-modes-diff",
    category: "data",
    categoryLabel: "Данные и хранение",
    question: "Чем отличаются режимы «На сервере» и «Только через приложение»?",
    answer: [
      "В режиме «На сервере» номера карт сохранены в базе сайта, поэтому зрители могут открыть вашу страницу и поддержать вас в любое время — даже когда компьютер и приложение выключены.",
      "В режиме «Только через приложение» база сервера вообще не хранит номера карт. Карты лежат только на вашем ПК и временно передаются странице, пока приложение запущено; как только вы его закрываете, страница показывает, что стрим не в сети.",
      "Вы можете свободно переключаться между этими двумя режимами в личном кабинете или в приложении.",
    ],
  },
  {
    id: "bank-monitoring-safety",
    category: "banks",
    categoryLabel: "Безопасность банков",
    question: "Насколько безопасен мониторинг банковских сайтов в приложении?",
    answer: [
      "Приложение работает исключительно в режиме чтения: оно только наблюдает за списком входящих переводов в открытой веб-странице вашего банка, чтобы вовремя показать алерт в OBS. Приложение не умеет совершать переводы и никогда не спрашивает ваш CVV, PIN или логин от банка через свои формы.",
      "Для каждого банка создаётся отдельная изолированная сессия встроенного браузера (WebView2), а встроенный фильтр адресов разрешает переходы только по официальным доменам выбранного банка.",
      "Авторизация в банке, cookies и распознанная история донатов сохраняются исключительно локально на вашем компьютере в зашифрованной базе данных и не передаются ни на сервер DiDonate, ни третьим лицам.",
    ],
  },
  {
    id: "stream-safe-obs",
    category: "banks",
    categoryLabel: "Безопасность банков",
    question: "Не попадут ли окна банков или баланс случайно на стрим?",
    answer: [
      "Окна банков в DiDonate автоматически защищаются системным флагом Windows от захвата экрана в OBS и Discord (работает на Windows 10 версии 2004+ и Windows 11).",
      "Дополнительно внутри окна можно одним кликом включить размытие балансов и сумм, либо полностью свернуть окно банка в фон — мониторинг продолжит работать.",
      "Как и при любом приёме прямых переводов, для полного спокойствия мы рекомендуем завести под стримы отдельную дебетовую карту.",
    ],
  },
  {
    id: "zero-commission",
    category: "general",
    categoryLabel: "Донаты и OBS",
    question: "Почему DiDonate не берёт комиссию?",
    answer: [
      "Потому что мы не являемся платёжным агрегатором и не пропускаем деньги через свои счета. Зритель просто копирует ваш номер карты и переводит деньги из своего банковского приложения напрямую вам.",
    ],
  },
  {
    id: "comment-delivery",
    category: "general",
    categoryLabel: "Донаты и OBS",
    question: "Почему зрителям лучше переводить с карты того же банка?",
    answer: [
      "Когда перевод идёт внутри одного банка (например, с Т-Банка на Т-Банк или со Сбера на Сбер), комментарий к переводу гарантированно доходит вместе с суммой, и приложение сразу озвучит ник и текст сообщения.",
      "При межбанковском переводе по номеру карты многие банки технически не передают текст комментария. Для таких случаев в приложении есть «Стрим-режим» — он всё равно покажет алерт на заданную сумму без текста.",
    ],
  },
  {
    id: "obs-and-da",
    category: "general",
    categoryLabel: "Донаты и OBS",
    question: "Как подключаются OBS-виджеты и DonationAlerts?",
    answer: [
      "Приложение поднимает локальный веб-сервер на вашем ПК и выдаёт готовые ссылки для Browser Source в OBS: AlertBox с вариациями и медиафайлами, полосу цели (Goal), статистику и бегущую строку.",
      "При желании во вкладке «DonationAlerts и API» можно подключить токен DonationAlerts — тогда каждый пойманный перевод также продублируется в ваши привычные алерты DA, а также в Discord или Webhook.",
    ],
  },
];

export function FaqAccordion() {
  const [category, setCategory] = useState<FaqCategory>("all");
  const [openId, setOpenId] = useState<string>(FAQ_ITEMS[0].id);

  const visibleItems =
    category === "all" ? FAQ_ITEMS : FAQ_ITEMS.filter((item) => item.category === category);

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap gap-2">
        {CATEGORIES.map((cat) => {
          const active = cat.id === category;
          return (
            <button
              key={cat.id}
              type="button"
              onClick={() => setCategory(cat.id)}
              className={`rounded-xl border px-4 py-2 text-xs font-semibold transition sm:text-sm ${
                active
                  ? "border-[#f43f8e]/70 bg-gradient-to-r from-[#ff9a76]/25 via-[#f43f8e]/25 to-[#8b5cf6]/25 text-white shadow-sm shadow-[#f43f8e]/20"
                  : "border-white/10 bg-white/5 text-white/70 hover:border-white/25 hover:text-white"
              }`}
            >
              {cat.label}
            </button>
          );
        })}
      </div>

      <div className="space-y-3">
        {visibleItems.map((item) => {
          const isOpen = openId === item.id;
          return (
            <SpotlightCard key={item.id} className="rounded-2xl">
              <button
                type="button"
                aria-expanded={isOpen}
                onClick={() => setOpenId(isOpen ? "" : item.id)}
                className="flex w-full items-center justify-between gap-4 px-5 py-4 text-left sm:px-6 sm:py-5"
              >
                <div className="min-w-0">
                  <span className="inline-block rounded-full border border-[#ff9a76]/30 bg-[#ff9a76]/10 px-2.5 py-0.5 text-[11px] font-medium text-[#ffbfa3]">
                    {item.categoryLabel}
                  </span>
                  <h3 className="mt-1.5 text-base font-bold text-white sm:text-lg">
                    {item.question}
                  </h3>
                </div>
                <span
                  className={`flex h-8 w-8 shrink-0 items-center justify-center rounded-xl border border-white/15 bg-white/5 text-lg font-medium text-white/80 transition-transform duration-200 ${
                    isOpen ? "rotate-45 border-[#f43f8e]/60 text-[#ffbfa3]" : ""
                  }`}
                >
                  +
                </span>
              </button>

              {isOpen && (
                <div className="space-y-2.5 border-t border-white/10 px-5 pb-5 pt-4 text-sm leading-relaxed text-white/75 sm:px-6">
                  {item.answer.map((paragraph) => (
                    <p key={paragraph}>{paragraph}</p>
                  ))}
                </div>
              )}
            </SpotlightCard>
          );
        })}
      </div>
    </div>
  );
}
