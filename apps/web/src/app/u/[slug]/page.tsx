import type { Metadata } from "next";
import { notFound } from "next/navigation";
import { DonatePageClient } from "@/components/DonatePageClient";
import { PublicPageResponse } from "@/lib/types";

export const dynamic = "force-dynamic";

async function fetchPublicPage(slug: string): Promise<PublicPageResponse | null> {
  const apiBase = process.env.INTERNAL_API_URL ?? "http://127.0.0.1:3111";
  try {
    const res = await fetch(`${apiBase}/api/v1/public/pages/${encodeURIComponent(slug)}`, {
      cache: "no-store",
      signal: AbortSignal.timeout(3000),
    });
    if (!res.ok) return null;
    return (await res.json()) as PublicPageResponse;
  } catch {
    return null;
  }
}

export async function generateMetadata({
  params,
}: {
  params: Promise<{ slug: string }>;
}): Promise<Metadata> {
  const { slug } = await params;
  const data = await fetchPublicPage(slug);
  if (!data) {
    return {
      title: "Страница не найдена — DiDonate",
    };
  }
  return {
    title: `${data.page.title} — DiDonate`,
    description:
      data.page.description ||
      `Поддержать ${data.streamer.display_name} напрямую на карту без комиссий.`,
    openGraph: {
      title: data.page.title,
      description:
        data.page.description ||
        `Прямые донаты на карту для ${data.streamer.display_name} без комиссий`,
      images: data.streamer.avatar_url ? [data.streamer.avatar_url] : undefined,
    },
  };
}

export default async function StreamerDonatePage({
  params,
}: {
  params: Promise<{ slug: string }>;
}) {
  const { slug } = await params;
  const data = await fetchPublicPage(slug);
  if (!data) {
    notFound();
  }
  return <DonatePageClient data={data} />;
}
