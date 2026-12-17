"use client";

import { useState } from "react";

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
      "Да. Весь исходный код DiDonate - веб-платформы, API-сервера и десктопного приложения - открыт на GitHub.",
      "Вы можете развернуть собственную копию на своём VPS или домене с помощью готового Docker Compose (PostgreSQL, API на Rust и веб-сайт на Next.js), прописать свои Twitch OAuth-ключи и полностью контролировать инфраструктуру.",
      "Чтобы десктопное приложение работало с вашим доменом вместо di.mjkey.ru, достаточно указать адрес вашего сайта в переменной окружения DIDONATE_API_URL или собрать клиент со своим URL по умолчанию.",
    ],
  },
  {
    id: "what-data-stored",
    category: "data",
    categoryLabel: "Данные и хранение",
    question: "Какие данные хранит сервер, а что остаётся только на моём ПК?",
    answer: [
      "На сервере хранится минимум, необходимый для работы вашей публичной донат-страницы: профиль Twitch (логин, имя, аватар), короткая ссылка (slug), оформление страницы, активные сессии и - только при выборе режима «На сервере» - номера ваших карт без срока действия и CVV.",
      "Сервер никогда не получает и не хранит ваши пароли от банков, СМС-коды, баланс счетов, историю операций, тексты сообщений от донатеров, суммы донатов, а также ваши картинки, звуки и цели для OBS.",
      "Когда зритель заполняет ник и сообщение и открывает QR-код на телефоне, эти данные передаются через локальный фрагмент ссылки прямо в браузере и не сохраняются в базе сервера.",
    ],
  },
  {
    id: "storage-modes-diff",
    category: "data",
    categoryLabel: "Данные и хранение",
    question: "Чем отличаются режимы «На сервере» и «Только через приложение»?",
    answer: [
      "В режиме «На сервере» номера карт сохранены в базе сайта, поэтому зрители могут открыть вашу страницу и поддержать вас в любое время - даже когда компьютер и приложение выключены.",
      "В режиме «Только через приложение» база сервера вообще не хранит номера карт. Карты лежат только на вашем ПК и временно передаются странице, пока приложение запущено; как только вы его закрываете, страница показывает, что стрим не в сети.",
      "Переключаться между режимами можно в любой момент в личном кабинете или в приложении.",
    ],
  },
  {
    id: "bank-monitoring-safety",
    category: "banks",
    categoryLabel: "Безопасность банков",
    question: "Насколько безопасен мониторинг банковских сайтов в приложении?",
    answer: [
      "Приложение работает исключительно в режиме чтения: оно наблюдает за списком входящих переводов в открытой веб-странице вашего банка, чтобы вовремя показать алерт в OBS. Приложение не совершает переводы и никогда не спрашивает CVV, PIN или логин от банка через свои формы.",
      "Для каждого банка создаётся отдельная изолированная сессия встроенного браузера (WebView2), а фильтр адресов разрешает переходы только по официальным доменам выбранного банка.",
      "Авторизация в банке, cookies и распознанная история донатов сохраняются локально на вашем компьютере в зашифрованной базе данных и не передаются ни на сервер DiDonate, ни третьим лицам.",
    ],
  },
  {
    id: "stream-safe-obs",
    category: "banks",
    categoryLabel: "Безопасность банков",
    question: "Не попадут ли окна банков или баланс случайно на стрим?",
    answer: [
      "Окна банков в DiDonate автоматически скрываются от захвата экрана в OBS и Discord (работает на Windows 10 версии 2004+ и Windows 11).",
      "Дополнительно внутри окна можно одним кликом включить размытие балансов и сумм, либо полностью свернуть окно банка в фон - отслеживание продолжит работать.",
      "Для полного спокойствия при приёме прямых переводов мы рекомендуем завести под стримы отдельную дебетовую карту.",
    ],
  },
  {
    id: "zero-commission",
    category: "general",
    categoryLabel: "Донаты и OBS",
    question: "Почему DiDonate не берёт комиссию?",
    answer: [
      "Сервис не выступает платёжным агрегатором и не пропускает деньги через свои счета. Зритель копирует номер вашей карты и переводит деньги из своего банковского приложения напрямую вам.",
    ],
  },
  {
    id: "comment-delivery",
    category: "general",
    categoryLabel: "Донаты и OBS",
    question: "Почему зрителям лучше переводить с карты того же банка?",
    answer: [
      "Когда перевод идёт внутри одного банка (например, с Т-Банка на Т-Банк или со Сбера на Сбер), комментарий к переводу гарантированно доходит вместе с суммой, и приложение сразу озвучит ник и текст сообщения.",
      "При межбанковском переводе по номеру карты многие банки технически не передают текст комментария. Для таких случаев в приложении предусмотрен «Стрим-режим» - он покажет алерт на заданную сумму без текста.",
    ],
  },
  {
    id: "obs-and-da",
    category: "general",
    categoryLabel: "Донаты и OBS",
    question: "Как подключаются OBS-виджеты и DonationAlerts?",
    answer: [
      "Приложение поднимает локальный веб-сервер на вашем ПК и выдаёт готовые ссылки для Browser Source в OBS: AlertBox с вариациями и медиафайлами, полосу цели, статистику и бегущую строку.",
      "При желании во вкладке «DonationAlerts и API» можно подключить токен DonationAlerts - каждый пойманный перевод также продублируется в ваши привычные алерты DA, в Discord или Webhook.",
    ],
  },
];

export function FaqAccordion() {
  const [category, setCategory] = useState<FaqCategory>("all");
  const [openId, setOpenId] = useState<string>(FAQ_ITEMS[0].id);

  const visibleItems =
    category === "all" ? FAQ_ITEMS : FAQ_ITEMS.filter((item) => item.category === category);

  return (
    <div>
      <div className="mb-5 flex flex-wrap gap-2 sm:mb-6">
        {CATEGORIES.map((cat) => {
          const active = cat.id === category;
          return (
            <button
              key={cat.id}
              type="button"
              onClick={() => setCategory(cat.id)}
              className={`rounded-lg border px-3 py-2 text-xs font-medium transition-colors sm:px-3.5 sm:text-sm ${
                active
                  ? "border-[var(--accent)] bg-[var(--accent-soft)] text-[var(--ink-primary)]"
                  : "border-[var(--border-subtle)] bg-[var(--bg-surface)] text-[var(--ink-secondary)] hover:border-[var(--border-strong)] hover:text-[var(--ink-primary)]"
              }`}
            >
              {cat.label}
            </button>
          );
        })}
      </div>

      <div className="border-t border-[var(--border-subtle)]">
        {visibleItems.map((item) => {
          const isOpen = openId === item.id;
          return (
            <div key={item.id} className="border-b border-[var(--border-subtle)]">
              <button
                type="button"
                aria-expanded={isOpen}
                onClick={() => setOpenId(isOpen ? "" : item.id)}
                className="flex w-full items-center justify-between gap-4 py-5 text-left transition-colors hover:text-[var(--accent)]"
              >
                <div className="min-w-0">
                  <span className="text-xs font-medium text-[var(--accent)]">
                    {item.categoryLabel}
                  </span>
                  <h3 className="font-display mt-1 text-base font-semibold text-[var(--ink-primary)] sm:text-lg">
                    {item.question}
                  </h3>
                </div>
                <span
                  className={`flex h-8 w-8 shrink-0 items-center justify-center rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] font-mono text-base text-[var(--ink-secondary)] transition-transform duration-150 ${
                    isOpen ? "rotate-45 border-[var(--accent)] text-[var(--accent)]" : ""
                  }`}
                >
                  +
                </span>
              </button>

              {isOpen && (
                <div className="max-w-[70ch] space-y-3 pb-6 text-sm leading-relaxed text-[var(--ink-secondary)]">
                  {item.answer.map((paragraph) => (
                    <p key={paragraph}>{paragraph}</p>
                  ))}
                </div>
              )}
            </div>
          );
        })}
      </div>
    </div>
  );
}
