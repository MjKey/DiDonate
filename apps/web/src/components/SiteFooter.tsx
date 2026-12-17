import Link from "next/link";

interface SiteFooterProps {
  banksCount?: number;
}

export function SiteFooter({ banksCount }: SiteFooterProps) {
  return (
    <footer className="mt-auto border-t border-white/10 bg-[#07050c]/60 backdrop-blur-md">
      <div className="mx-auto flex max-w-6xl flex-wrap items-center justify-between gap-4 px-5 py-6 text-xs text-white/50">
        <div className="flex items-center gap-2.5">
          <img src="/logo.png" alt="DiDonate" className="h-6 w-6 rounded-lg opacity-90" />
          <span>
            <strong className="text-white/80">DiDonate</strong> · прямые переводы стримерам без
            комиссий
            {typeof banksCount === "number" ? ` · банков в системе: ${banksCount}` : ""}
          </span>
        </div>

        <div className="flex flex-wrap items-center gap-4">
          <Link href="/faq" className="transition hover:text-[#ffbfa3]">
            F.A.Q. и безопасность
          </Link>
          <Link href="/dashboard" className="transition hover:text-[#ffbfa3]">
            Личный кабинет
          </Link>
          <a
            href="https://github.com/MjKey/DiDonate"
            target="_blank"
            rel="noopener noreferrer"
            className="transition hover:text-[#ffbfa3]"
          >
            Открытый исходный код
          </a>
        </div>
      </div>
    </footer>
  );
}
