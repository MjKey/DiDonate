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
      <span className="rounded-xl border border-slate-800 bg-slate-900 px-3.5 py-1.5 text-slate-400">
        Проверка...
      </span>
    );
  }

  if (me) {
    return (
      <Link
        href="/dashboard"
        className="inline-flex items-center gap-2 rounded-xl bg-violet-600 px-3.5 py-1.5 font-medium text-white transition hover:bg-violet-500"
      >
        {me.user.avatar_url && (
          <img
            src={me.user.avatar_url}
            alt={me.user.display_name}
            className="h-5 w-5 rounded-full"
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
      className="inline-flex items-center gap-2 rounded-xl bg-violet-600 px-4 py-1.5 font-medium text-white transition hover:bg-violet-500"
    >
      Войти через Twitch
    </a>
  );
}
