"use client";

import Link from "next/link";
import { useEffect, useState } from "react";
import { MeResponse } from "@/lib/types";

interface HeaderAuthButtonProps {
  pill?: boolean;
  shortLabel?: boolean;
}

export function HeaderAuthButton({
  pill = false,
  shortLabel = false,
}: HeaderAuthButtonProps) {
  const [me, setMe] = useState<MeResponse | null>(null);
  const [loaded, setLoaded] = useState(false);

  useEffect(() => {
    fetch("/api/v1/me", { credentials: "include" })
      .then((res) => (res.ok ? (res.json() as Promise<MeResponse>) : null))
      .then((data) => setMe(data))
      .catch(() => setMe(null))
      .finally(() => setLoaded(true));
  }, []);

  const radiusClass = pill ? "rounded-full px-3.5 py-1.5 sm:px-4 sm:py-2" : "rounded-xl px-4 py-2";

  if (!loaded) {
    return (
      <span
        className={`inline-block shrink-0 border border-[var(--border-subtle)] bg-[var(--bg-surface-2)] text-xs font-medium text-[var(--ink-muted)] ${radiusClass}`}
      >
        {shortLabel ? "..." : "Загрузка..."}
      </span>
    );
  }

  if (me) {
    return (
      <Link
        href="/dashboard"
        className={`btn-primary shrink-0 whitespace-nowrap text-xs sm:text-sm ${
          pill ? "!rounded-full !px-3.5 !py-1.5 sm:!px-4" : "!px-3.5 !py-1.5"
        }`}
      >
        {me.user.avatar_url && (
          <img
            src={me.user.avatar_url}
            alt={me.user.display_name}
            className="h-5 w-5 rounded-full border border-white/40"
            referrerPolicy="no-referrer"
          />
        )}
        <span>{shortLabel ? "Кабинет" : `Кабинет (${me.user.display_name})`}</span>
      </Link>
    );
  }

  return (
    <a
      href="/api/v1/auth/twitch"
      className={`btn-primary shrink-0 whitespace-nowrap text-xs sm:text-sm ${
        pill ? "!rounded-full !px-3.5 !py-1.5 sm:!px-4" : "!px-4 !py-1.5"
      }`}
    >
      {shortLabel ? "Войти" : "Войти через Twitch"}
    </a>
  );
}
