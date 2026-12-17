import type { Metadata } from "next";
import { DashboardClient } from "@/components/DashboardClient";
import { FloatingOrbNav } from "@/components/FloatingOrbNav";
import { SiteFooter } from "@/components/SiteFooter";

export const metadata: Metadata = {
  title: "Личный кабинет — DiDonate",
};

export default function DashboardPage() {
  return (
    <>
      <FloatingOrbNav active="dashboard" />
      <DashboardClient />
      <SiteFooter />
    </>
  );
}
