"use client";

import Link from "next/link";
import { useEffect, useState } from "react";
import { MeResponse } from "@/lib/types";

export function HeaderAuthButton() {
  const [me, setMe] = useState<MeResponse | null>(null);
  const [loaded, setLoaded] = useState(false);

  useEffect(() => {
    fetch("/api/v1/me", { credentials: "include" })
      .then((res) => (res.ok ? (res.json() as Promise<MeResponse>) : null))
      .then((data) => setMe(data))
      .catch(() => setMe(null))
      .finally(() => setLoaded(true));
  }, []);

  if (!loaded) {
    return (
      <span className="inline-block rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3.5 py-1.5 text-xs font-medium text-[var(--ink-muted)]">
        Загрузка...
      </span>
    );
  }

  if (me) {
    return (
      <Link href="/dashboard" className="btn-primary px-3.5 py-1.5 text-xs sm:text-sm">
        {me.user.avatar_url && (
          <img
            src={me.user.avatar_url}
            alt={me.user.display_name}
            className="h-5 w-5 rounded-full border border-[var(--border-strong)]"
            referrerPolicy="no-referrer"
          />
        )}
        <span>Кабинет ({me.user.display_name})</span>
      </Link>
    );
  }

  return (
    <a href="/api/v1/auth/twitch" className="btn-primary px-4 py-1.5 text-xs sm:text-sm">
      Войти через Twitch
    </a>
  );
}
