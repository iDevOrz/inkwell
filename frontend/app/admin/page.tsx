import { AdminShell } from "@/components/admin-shell";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader } from "@/components/ui/card";
import { adminData } from "@/lib/inkwell";

export const metadata = { title: "仪表盘 · Inkwell" };

const metrics = [
  ["published_posts", "已发布文章"], ["drafts", "草稿"], ["notes", "笔记"],
  ["pending_comments", "待审核评论"], ["pending_reviews", "待审阅"], ["media", "媒体文件"],
] as const;

type Row = { id: number; title: string; url: string; date: string };
type Dashboard = {
  stats: Record<(typeof metrics)[number][0], number>;
  reviews: Row[];
  recent_posts: Row[];
  comments: (Row & { author: string; body: string })[];
};

export default async function Dashboard() {
  const data = await adminData<Dashboard>("dashboard", "/admin");
  return (
    <AdminShell site={data.site_title} user={data.user} sidebarOpen={data.sidebarOpen} csrf={data.csrf} title="仪表盘">
      <div className="@container/dashboard mx-auto w-full min-w-0 max-w-7xl space-y-4 px-3 py-4 sm:px-6 sm:py-6">
        <div className="flex flex-wrap gap-2">
          <Button asChild><a href="/admin/posts/new">写文章</a></Button>
          <Button variant="outline" asChild><a href="/admin/notes/new">记笔记</a></Button>
        </div>
        <div className="grid grid-cols-2 gap-2.5 @min-[30rem]/dashboard:grid-cols-3 @min-[60rem]/dashboard:grid-cols-6">
          {metrics.map(([key, label]) => <Card key={key} className="min-w-0 py-3 sm:py-4"><CardContent className="min-w-0 px-3 sm:px-4">
            <p className="text-sm text-muted-foreground">{label}</p>
            <p className="mt-1 text-2xl font-semibold tabular-nums [overflow-wrap:anywhere] sm:text-3xl">{data.stats[key]}</p>
          </CardContent></Card>)}
        </div>
        <div className="grid min-w-0 gap-4 @min-[45rem]/dashboard:grid-cols-2">
          <Queue title="内容审阅" href="/admin/review" items={data.reviews} />
          <Queue title="待审核评论" href="/admin/comments" items={data.comments} />
        </div>
        <Queue title="最近更新" href="/admin/posts" items={data.recent_posts} />
      </div>
    </AdminShell>
  );
}

function Queue({ title, href, items }: { title: string; href: string; items: (Row & { body?: string; author?: string })[] }) {
  return (
    <Card className="min-w-0 gap-2 py-3 sm:py-4">
      <CardHeader className="flex flex-wrap items-center justify-between gap-x-2 gap-y-1 px-4 sm:px-5">
        <h2 className="min-w-0 text-sm font-semibold sm:text-base">{title}</h2>
        <Button variant="ghost" size="sm" asChild className="shrink-0"><a href={href}>查看全部</a></Button>
      </CardHeader>
      <CardContent className="min-w-0 px-4 sm:px-5">
        {items.length === 0 ? <p className="text-sm text-muted-foreground">暂无内容。</p> :
        <ul className="divide-y divide-border [overflow-wrap:anywhere]">
          {items.map((item) => <li key={item.id} className="py-2 text-sm">
            <a className="font-medium hover:underline" href={item.url}>{item.author && item.author + " · "}{item.title}</a>
            {item.body && <p className="line-clamp-2">{item.body}</p>}
            <p className="text-xs text-muted-foreground">{item.date}</p>
          </li>)}
        </ul>}
      </CardContent>
    </Card>
  );
}
