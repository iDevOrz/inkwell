import { AdminPage, resource, type Search } from "@/components/admin-page";
import { ConfirmForm } from "@/components/confirm-form";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";

export const metadata = { title: "评论 · Inkwell" };

type Comments = {
  counts: { value: string; label: string; count: number; active: boolean }[];
  comments: { id: number; author: string; email: string; body: string; status: string; status_label: string;
    created_label: string; content_title: string; content_admin_url: string }[];
  pagination: { prev_url: string | null; next_url: string | null };
};

const actions = [["approved", "approve", "通过"], ["pending", "pending", "待审核"], ["spam", "spam", "标为垃圾"]] as const;

export default async function Page({ searchParams }: { searchParams: Search }) {
  const context = await resource<Comments>("comments", searchParams);
  const { comments, counts, pagination } = context.data;
  return <AdminPage context={context} title="评论">
    <nav className="flex flex-wrap gap-1" aria-label="评论状态">
      {counts.map(({ value, label, count, active }) => <Button key={value} variant={active ? "secondary" : "ghost"} size="sm" asChild>
        <a href={"/admin/comments?status=" + value} aria-current={active ? "true" : undefined}>{label} {count}</a>
      </Button>)}
    </nav>
    {!comments.length && <p className="text-muted-foreground">暂无评论。</p>}
    {comments.map((item) => {
      const path = "/admin/comments/" + item.id + "/status";
      return <Card key={item.id}><CardContent className="grid gap-2">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <p><strong>{item.author}</strong> <span className="text-sm text-muted-foreground">{item.email}</span></p>
          <span className="text-sm text-muted-foreground">{item.status_label} · {item.created_label}</span>
        </div>
        <a href={item.content_admin_url} className="text-sm hover:underline">{item.content_title}</a>
        <p className="whitespace-pre-wrap">{item.body}</p>
        <div className="flex flex-wrap gap-2">
          {actions.filter(([status]) => status !== item.status).map(([, action, label]) =>
            <ConfirmForm key={action} path={path} csrf={context.csrf} label={label} fields={{ action }} />)}
          <ConfirmForm path={path} csrf={context.csrf} label="删除" fields={{ action: "delete" }} message="删除这条评论？" />
        </div>
      </CardContent></Card>;
    })}
    <nav aria-label="分页" className="flex gap-2">
      {pagination.prev_url && <Button variant="outline" asChild><a href={pagination.prev_url}>上一页</a></Button>}
      {pagination.next_url && <Button variant="outline" asChild><a href={pagination.next_url}>下一页</a></Button>}
    </nav>
  </AdminPage>;
}
