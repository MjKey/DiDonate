import Link from "next/link";
import { HeaderAuthButton } from "@/components/HeaderAuthButton";

interface SiteHeaderProps {
  active?: "home" | "faq" | "dashboard";
}

export function SiteHeader({ active }: SiteHeaderProps) {
  return (
    <header className="sticky top-0 z-30 border-b border-white/10 bg-[#08060f]/75 backdrop-blur-xl">
      <div className="mx-auto flex max-w-6xl flex-wrap items-center justify-between gap-3 px-5 py-3.5">
        <Link href="/" className="group flex items-center gap-3">
          <img
            src="/logo.png"
            alt="DiDonate"
            className="h-9 w-9 rounded-xl shadow-md shadow-[#f43f8e]/25 transition duration-200 group-hover:scale-105"
          />
          <div className="leading-tight">
            <div className="text-brand-gradient text-lg font-extrabold tracking-tight">
              DiDonate
            </div>
            <div className="text-[11px] text-white/50">Прямые донаты на карту</div>
          </div>
        </Link>

        <nav className="flex flex-wrap items-center gap-1.5 sm:gap-2">
          <Link
            href="/"
            className={`rounded-xl px-3 py-1.5 text-xs font-medium transition sm:text-sm ${
              active === "home"
                ? "bg-white/10 text-white"
                : "text-white/70 hover:bg-white/5 hover:text-white"
            }`}
          >
            Главная
          </Link>
          <Link
            href="/faq"
            className={`rounded-xl px-3 py-1.5 text-xs font-medium transition sm:text-sm ${
              active === "faq"
                ? "bg-white/10 text-white"
                : "text-white/70 hover:bg-white/5 hover:text-white"
            }`}
          >
            F.A.Q.
          </Link>
          <a
            href="https://github.com/MjKey/DiDonate/actions"
            target="_blank"
            rel="noopener noreferrer"
            className="rounded-xl px-3 py-1.5 text-xs font-medium text-white/70 transition hover:bg-white/5 hover:text-white sm:text-sm"
          >
            Скачать
          </a>
          <a
            href="https://github.com/MjKey/DiDonate"
            target="_blank"
            rel="noopener noreferrer"
            className="hidden rounded-xl px-3 py-1.5 text-xs font-medium text-white/70 transition hover:bg-white/5 hover:text-white sm:inline-block sm:text-sm"
          >
            GitHub
          </a>
          <div className="pl-1">
            <HeaderAuthButton />
          </div>
        </nav>
      </div>
    </header>
  );
}
