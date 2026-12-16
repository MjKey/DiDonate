import type { Metadata } from "next";
import { StorageModeChooser } from "@/components/StorageModeChooser";

export const metadata: Metadata = {
  title: "Выбор режима хранения карт — DiDonate",
};

export default function StorageOnboardingPage() {
  return (
    <main className="mx-auto max-w-3xl px-5 py-12">
      <StorageModeChooser />
    </main>
  );
}
