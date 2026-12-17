import type { Metadata } from "next";
import { SiteFooter } from "@/components/SiteFooter";
import { SiteHeader } from "@/components/SiteHeader";
import { StorageModeChooser } from "@/components/StorageModeChooser";

export const metadata: Metadata = {
  title: "Выбор режима хранения карт - DiDonate",
};

export default function StorageOnboardingPage() {
  return (
    <>
      <SiteHeader />
      <main className="mx-auto w-full max-w-3xl flex-1 px-5 py-12">
        <StorageModeChooser />
      </main>
      <SiteFooter />
    </>
  );
}
