"use client";

import { useEffect, useState } from "react";
import { useRouter } from "next/navigation";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Textarea } from "@/components/ui/textarea";

type Mode = "respond" | "review";

export function AgentReviewHandoff({ contentId, endpoint, openIds, activity }: {
  contentId: string;
  endpoint: string;
  openIds: number[];
  activity: string;
}) {
  const router = useRouter();
  const [mode, setMode] = useState<Mode>(openIds.length ? "respond" : "review");
  const [watching, setWatching] = useState(false);
  const [copyStatus, setCopyStatus] = useState("");
  const [syncStatus, setSyncStatus] = useState("");
  const instruction = [
    "使用已连接的 Inkwell MCP 完成此任务。只处理下方指定的内容。",
    `先调用 content_get { "id": ${contentId} } 读取正文，再调用 annotation_list { "content_id": ${contentId}, "status": "all" } 查看已有批注。`,
    ...(mode === "review" ? [
      "审读正文，将值得作者检查的新发现用 annotation_create 写回。优先用 inline 并提供正文中的准确 quote，整篇意见用 general。避免重复已有批注。",
    ] : [
      `处理这些批注 ID 中仍处于 open 状态的项目：${openIds.join(", ") || "无"}。如果都已关闭，向我说明后结束。`,
      "如需修改正文，用 proposal_create 提交一份完整 Markdown 建议稿，把 content.updated_at 作为 expected_updated_at 传入。随后用 annotation_reply 逐条回帖，说明改动，并把建议稿编号传给 proposal_id。仅在建议稿已覆盖该意见时标记 addressed。遇到版本冲突先重新读取正文。",
    ]),
    "由作者决定是否接受建议、关闭批注或发布。完成后简要汇报。",
  ].join("\n");

  useEffect(() => {
    if (!watching) return;
    let active = true;
    let request: AbortController | undefined;
    let latest = activity;
    async function check() {
      if (document.hidden || request) return;
      request = new AbortController();
      try {
        const response = await fetch(endpoint, { cache: "no-store", signal: request.signal });
        if (!active) return;
        if (response.redirected || response.status === 401 || response.status === 403) {
          setSyncStatus("登录已失效，重新登录后可继续追踪。");
          setWatching(false);
          return;
        }
        if (!response.ok) throw new Error("Review sync failed");
        const payload = await response.json();
        if (!active) return;
        const next = JSON.stringify([payload.data.annotations, payload.data.proposals]);
        if (next !== latest) {
          latest = next;
          router.refresh();
          setSyncStatus("已收到新的审阅动态。");
        }
      } catch {
        if (active) setSyncStatus("暂时无法同步，稍后会自动重试。");
      } finally {
        request = undefined;
      }
    }
    void check();
    const interval = window.setInterval(check, 8000);
    document.addEventListener("visibilitychange", check);
    return () => {
      active = false;
      request?.abort();
      window.clearInterval(interval);
      document.removeEventListener("visibilitychange", check);
    };
  }, [activity, endpoint, router, watching]);

  function toggleWatching() {
    setSyncStatus(watching ? "已暂停追踪。" : "正在追踪批注、回复和建议稿。");
    setWatching(!watching);
  }

  return <Card>
    <CardHeader><CardTitle>交给外部 AI</CardTitle></CardHeader>
    <CardContent className="grid gap-3 text-sm">
      <p className="text-muted-foreground">在已连接本站 MCP 的 Agent 中运行任务。<a href="/admin/tokens" className="underline">MCP Token</a> 用于授权访问本站。</p>
      <div className="flex flex-wrap gap-2">
        <Button type="button" size="sm" variant={mode === "review" ? "default" : "outline"} aria-pressed={mode === "review"}
          onClick={() => { setMode("review"); setCopyStatus(""); }}>审阅并添加批注</Button>
        <Button type="button" size="sm" variant={mode === "respond" ? "default" : "outline"} aria-pressed={mode === "respond"}
          disabled={!openIds.length} onClick={() => { setMode("respond"); setCopyStatus(""); }}>处理待解决批注{openIds.length ? `（${openIds.length}）` : ""}</Button>
      </div>
      <Textarea aria-label="外部 AI 审阅任务" value={instruction} rows={4} readOnly />
      <div className="flex flex-wrap items-center gap-2">
        <Button type="button" size="sm" disabled={mode === "respond" && !openIds.length} onClick={async () => {
          try {
            await navigator.clipboard.writeText(instruction);
            setCopyStatus("任务已复制。");
            setSyncStatus("正在追踪批注、回复和建议稿。");
            setWatching(true);
          } catch {
            setCopyStatus("请从上方文本框手动复制任务。");
          }
        }}>复制任务</Button>
        <Button type="button" size="sm" variant="outline" aria-pressed={watching} onClick={toggleWatching}>
          {watching ? "暂停追踪" : "追踪更新"}
        </Button>
      </div>
      <p role="status" className="empty:hidden text-muted-foreground">{copyStatus}{copyStatus && syncStatus ? " " : ""}{syncStatus}</p>
    </CardContent>
  </Card>;
}
