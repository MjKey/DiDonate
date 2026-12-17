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
      <span className="rounded-xl border border-white/10 bg-white/5 px-3.5 py-2 text-xs font-medium text-white/60">
        Загрузка...
      </span>
    );
  }

  if (me) {
    return (
      <Link
        href="/dashboard"
        className="btn-brand inline-flex items-center gap-2 rounded-xl px-4 py-2 text-xs font-semibold sm:text-sm"
      >
        {me.user.avatar_url && (
          <img
            src={me.user.avatar_url}
            alt={me.user.display_name}
            className="h-5 w-5 rounded-full border border-white/40"
            referrerPolicy="no-referrer"
          />
        )}
        <span>Кабинет ({me.user.display_name})</span>
      </Link>
    );
  }

  return (
    <a
      href="/api/v1/auth/twitch"
      className="btn-brand inline-flex items-center gap-2 rounded-xl px-4 py-2 text-xs font-semibold sm:text-sm"
    >
      Войти через Twitch
    </a>
  );
}
