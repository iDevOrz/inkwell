import { AdminShell } from "@/components/admin-shell";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { adminData } from "@/lib/inkwell";

export const metadata = { title: "仪表盘 · Inkwell" };

const metrics = [
  ["published_posts", "已发布文章"], ["drafts", "草稿"], ["notes", "笔记"],
  ["pending_comments", "待审核评论"], ["pending_reviews", "待 Review"], ["media", "媒体文件"],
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
      <main className="mx-auto w-full max-w-6xl space-y-5 px-4 py-7 sm:px-7">
        <div className="flex gap-2">
          <Button asChild><a href="/admin/posts/new">写文章</a></Button>
          <Button variant="outline" asChild><a href="/admin/notes/new">记笔记</a></Button>
        </div>
        <div className="grid grid-cols-2 gap-3 lg:grid-cols-3">
          {metrics.map(([key, label]) => <Card key={key}><CardContent>
            <p className="text-sm text-muted-foreground">{label}</p>
            <p className="mt-1 text-3xl font-semibold tabular-nums">{data.stats[key]}</p>
          </CardContent></Card>)}
        </div>
        <div className="grid gap-5 lg:grid-cols-2">
          <Queue title="Review 队列" href="/admin/review" items={data.reviews} />
          <Queue title="待审核评论" href="/admin/comments" items={data.comments} />
        </div>
        <Queue title="最近更新" href="/admin/posts" items={data.recent_posts} />
      </main>
    </AdminShell>
  );
}

function Queue({ title, href, items }: { title: string; href: string; items: (Row & { body?: string; author?: string })[] }) {
  return (
    <Card>
      <CardHeader className="flex items-center justify-between">
        <CardTitle>{title}</CardTitle>
        <Button variant="ghost" size="sm" asChild><a href={href}>查看全部</a></Button>
      </CardHeader>
      <CardContent>
        {items.length === 0 && <p className="text-sm text-muted-foreground">暂无内容。</p>}
        <ul className="divide-y divide-border">
          {items.map((item) => <li key={item.id} className="py-2 text-sm">
            <a className="font-medium hover:underline" href={item.url}>{item.author && item.author + " · "}{item.title}</a>
            {item.body && <p className="line-clamp-2">{item.body}</p>}
            <p className="text-xs text-muted-foreground">{item.date}</p>
          </li>)}
        </ul>
      </CardContent>
    </Card>
  );
}
