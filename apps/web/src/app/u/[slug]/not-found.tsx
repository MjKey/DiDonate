import Link from "next/link";

export default function DonatePageNotFound() {
  return (
    <main className="mx-auto max-w-lg px-5 py-20 text-center">
      <div className="rounded-3xl border border-slate-800 bg-slate-900/80 p-8">
        <h1 className="text-2xl font-bold text-white">Страница доната не найдена</h1>
        <p className="mt-2 text-sm text-slate-400">
          Проверьте правильность ссылки или попросите стримера включить публикацию в личном
          кабинете.
        </p>
        <Link
          href="/"
          className="mt-6 inline-block rounded-xl bg-violet-600 px-5 py-2.5 text-sm font-semibold text-white hover:bg-violet-500"
        >
          На главную DiDonate
        </Link>
      </div>
    </main>
  );
}
