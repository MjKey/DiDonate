import Link from "next/link";
import { SiteFooter } from "@/components/SiteFooter";
import { SiteHeader } from "@/components/SiteHeader";

export default function DonatePageNotFound() {
  return (
    <>
      <SiteHeader />
      <main className="mx-auto flex w-full max-w-lg flex-1 items-center px-5 py-20 text-center">
        <div className="glass-card w-full rounded-3xl p-8">
          <h1 className="text-2xl font-bold text-white">Страница доната не найдена</h1>
          <p className="mt-2.5 text-sm text-white/65">
            Проверьте правильность ссылки или попросите стримера включить публикацию в личном
            кабинете.
          </p>
          <Link
            href="/"
            className="btn-brand mt-6 inline-block rounded-xl px-6 py-2.5 text-sm font-semibold"
          >
            На главную DiDonate
          </Link>
        </div>
      </main>
      <SiteFooter />
    </>
  );
}
