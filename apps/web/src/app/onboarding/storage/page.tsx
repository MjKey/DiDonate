import type { Metadata } from "next";
import { FloatingOrbNav } from "@/components/FloatingOrbNav";
import { SiteFooter } from "@/components/SiteFooter";
import { StorageModeChooser } from "@/components/StorageModeChooser";

export const metadata: Metadata = {
  title: "Выбор режима хранения карт — DiDonate",
};

export default function StorageOnboardingPage() {
  return (
    <>
      <FloatingOrbNav />
      <main className="mx-auto w-full max-w-3xl flex-1 px-5 pb-14 pt-24 sm:pt-28">
        <StorageModeChooser />
      </main>
      <SiteFooter />
    </>
  );
}
