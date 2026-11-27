"use client";

import { useState } from "react";
import { useRouter } from "next/navigation";
import { Field } from "@/components/form-fields";
import { Button } from "@/components/ui/button";
import { CopyLink } from "@/components/copy-link";

export function TokenCreate({ csrf, scopes }: {
  csrf: string;
  scopes: { value: string; label: string; checked: boolean }[];
}) {
  const router = useRouter();
  const [busy, setBusy] = useState(false);
  const [token, setToken] = useState("");
  const [error, setError] = useState("");
  return <form method="post" action="/admin/tokens" className="grid max-w-xl gap-4" onSubmit={async (event) => {
    event.preventDefault();
    const form = event.currentTarget;
    const fields = new URLSearchParams();
    for (const [key, value] of new FormData(form)) if (typeof value === "string") fields.append(key, value);
    setBusy(true);
    setError("");
    try {
      const response = await fetch("/api/admin/tokens", { method: "POST", body: fields, redirect: "manual" });
      if (response.type === "opaqueredirect" || response.status === 401) {
        window.location.assign("/admin/login?next=/admin/tokens");
        return;
      }
      const value: { token?: string; error?: string } = await response.json();
      if (!response.ok || !value.token) {
        setError(value.error ?? "创建失败。");
        return;
      }
      setToken(value.token);
      form.reset();
      router.refresh();
    } catch {
      setError("无法确认创建结果，请刷新列表后检查。");
    } finally {
      setBusy(false);
    }
  }}>
    <input type="hidden" name="_csrf" value={csrf} />
    <Field label="名称" name="name" required />
    <fieldset className="flex flex-wrap gap-3 text-sm">
      <legend className="mb-2 font-medium">权限</legend>
      {scopes.map((scope) => <label key={scope.value} className="flex items-center gap-2">
        <input type="checkbox" name={"scope_" + scope.value} value="1" defaultChecked={scope.checked} />{scope.label}
      </label>)}
    </fieldset>
    <Button className="justify-self-start" type="submit" disabled={busy}>{busy ? "创建中…" : "创建 Token"}</Button>
    {error && <p role="alert" className="text-destructive">{error}</p>}
    {token && <div className="grid gap-2 rounded-md border border-border p-3">
      <p role="status">Token 只显示这一次。</p>
      <code className="break-all">{token}</code>
      <CopyLink href={token} label="复制 Token" />
    </div>}
  </form>;
}
