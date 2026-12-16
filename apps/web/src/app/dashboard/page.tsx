import type { Metadata } from "next";
import { DashboardClient } from "@/components/DashboardClient";

export const metadata: Metadata = {
  title: "Личный кабинет — DiDonate",
};

export default function DashboardPage() {
  return <DashboardClient />;
}
