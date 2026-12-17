import type { Metadata } from "next";
import { DashboardClient } from "@/components/DashboardClient";
import { SiteFooter } from "@/components/SiteFooter";
import { SiteHeader } from "@/components/SiteHeader";

export const metadata: Metadata = {
  title: "Личный кабинет - DiDonate",
};

export default function DashboardPage() {
  return (
    <>
      <SiteHeader active="dashboard" />
      <DashboardClient />
      <SiteFooter />
    </>
  );
}
