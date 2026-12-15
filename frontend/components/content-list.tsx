import { AdminShell } from "@/components/admin-shell";
import { ConfirmForm } from "@/components/confirm-form";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { adminData } from "@/lib/inkwell";

type ContentList = {
  heading: string;
  status: string;
  q: string;
  notice: string | null;
  error: string | null;
  counts: { value: string; label: string; count: number; active: boolean }[];
  items: { reader_views_30d?: number; id: number; title: string; slug: string; status: string; status_label: string; review_label: string; private: boolean; url: string; date: string; promoted_id: number | null }[];
  pagination: { prev_url: string | null; next_url: string | null };
};

export async function ContentListPage({ kind, searchParams }: {
  kind: "posts" | "pages" | "notes";
  searchParams: Promise<Record<string, string | undefined>>;
}) {
  const query = new URLSearchParams();
  const params = await searchParams;
  for (const key of ["page", "status", "q", "notice", "error"]) {
    const value = params[key];
    if (typeof value === "string") query.set(key, value);
  }
  const path = "/admin/" + kind;
  const suffix = query.size ? "?" + query : "";
  const data = await adminData<ContentList>("content/" + kind + suffix, path + suffix);
  return (
    <AdminShell site={data.site_title} user={data.user} sidebarOpen={data.sidebarOpen} csrf={data.csrf} title={data.heading}
      actions={<Button asChild><a href={path + "/new"}>新建{data.heading}</a></Button>}>
      <div className="mx-auto w-full min-w-0 max-w-6xl space-y-4 px-4 py-6 sm:px-7">
        {data.notice && <p role="status">{data.notice}</p>}
        {data.error && <p role="alert" className="text-destructive">{data.error}</p>}
        <nav className="flex flex-wrap gap-1" aria-label="状态筛选">
          {data.counts.map((option) => <Button key={option.value} size="sm" variant={option.active ? "secondary" : "ghost"} asChild>
            <a href={path + "?status=" + option.value} aria-current={option.active ? "true" : undefined}>{option.label} {option.count}</a>
          </Button>)}
        </nav>
        <form action={path} method="get" className="flex gap-2">
          <input type="hidden" name="status" value={data.status} />
          <Input name="q" type="search" defaultValue={data.q} aria-label="搜索标题或正文" placeholder="搜索标题或正文…" className="max-w-sm" />
          <Button variant="outline" type="submit">搜索</Button>
        </form>
        <Card>
          <CardContent className="overflow-auto">
            {data.items.length === 0 ? <p className="text-sm text-muted-foreground">这里还没有内容。</p> :
              <table className="w-full text-left text-sm">
                <thead className="text-muted-foreground"><tr><th className="pr-5">标题</th><th className="pr-5 whitespace-nowrap">状态</th><th className="pr-5 whitespace-nowrap">Review</th>{kind === "posts" && <th className="pr-5 whitespace-nowrap" title="排除疑似机器人">近 30 天浏览</th>}<th className="pr-5 whitespace-nowrap">更新时间</th><th>操作</th></tr></thead>
                <tbody className="divide-y divide-border">
                  {data.items.map((item) => {
                    const base = path + "/" + item.id;
                    const trashed = item.status === "trash";
                    return <tr key={item.id}>
                      <td className="py-3 pr-5"><a href={item.url} className="font-medium hover:underline">{item.title}</a><p className="text-xs text-muted-foreground">{item.slug}{item.private && " · 私密"}</p></td>
                      <td className="pr-5 whitespace-nowrap">{item.status_label}</td><td className="pr-5 whitespace-nowrap">{item.review_label || "—"}</td>
                      {kind === "posts" && <td className="pr-5 whitespace-nowrap tabular-nums">
                        <a className="underline underline-offset-4" href={`/admin?tab=content&article=${item.id}&days=30&traffic=readers`}
                          aria-label={`查看《${item.title}》的内容分析`}>{item.reader_views_30d?.toLocaleString("zh-CN") ?? "统计"}</a>
                      </td>}
                      <td className="pr-5 whitespace-nowrap text-muted-foreground">{item.date}</td>
                      <td><div className="flex flex-wrap gap-1">
                        <Button variant="ghost" size="sm" asChild><a href={item.url}>编辑</a></Button>
                        <Button variant="ghost" size="sm" asChild><a href={base + "/annotate"}>批注</a></Button>
                        {kind === "notes" && (item.promoted_id
                          ? <Button variant="ghost" size="sm" asChild><a href={"/admin/posts/" + item.promoted_id + "/edit"}>已转文章</a></Button>
                          : <ConfirmForm path={base + "/promote"} csrf={data.csrf} label="转为文章" fields={{ status: "draft" }} />)}
                        {kind !== "notes" && !trashed && item.status !== "published" && <ConfirmForm path={base + "/publish"} csrf={data.csrf} label="发布" />}
                        {trashed && <ConfirmForm path={base + "/restore"} csrf={data.csrf} label="恢复" />}
                        <ConfirmForm path={base + "/delete"} csrf={data.csrf} label={trashed ? "彻底删除" : "删除"}
                          message={trashed ? "彻底删除后无法恢复，确定吗？" : "移入回收站？"} fields={trashed ? { permanent: "1" } : undefined} />
                      </div></td>
                    </tr>;
                  })}
                </tbody>
              </table>}
          </CardContent>
        </Card>
        <nav aria-label="分页" className="flex gap-2">
          {data.pagination.prev_url && <Button variant="outline" asChild><a href={data.pagination.prev_url}>上一页</a></Button>}
          {data.pagination.next_url && <Button variant="outline" asChild><a href={data.pagination.next_url}>下一页</a></Button>}
        </nav>
      </div>
    </AdminShell>
  );
}
