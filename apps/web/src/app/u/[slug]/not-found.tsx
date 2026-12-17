import Link from "next/link";
import { FloatingOrbNav } from "@/components/FloatingOrbNav";
import { SiteFooter } from "@/components/SiteFooter";

export default function DonatePageNotFound() {
  return (
    <>
      <FloatingOrbNav />
      <main className="mx-auto flex w-full max-w-lg flex-1 items-center px-5 pb-16 pt-28 text-center">
        <div className="surface w-full p-8">
          <h1 className="font-display text-2xl font-bold text-[var(--ink-primary)]">
            Страница доната не найдена
          </h1>
          <p className="mt-2.5 text-sm text-[var(--ink-secondary)]">
            Проверьте правильность ссылки или попросите стримера включить публикацию в личном
            кабинете.
          </p>
          <Link href="/" className="btn-primary mt-6 px-6 py-2.5 text-sm">
            На главную DiDonate
          </Link>
        </div>
      </main>
      <SiteFooter />
    </>
  );
}
