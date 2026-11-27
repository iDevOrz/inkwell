import { AdminPage, resource, type Search } from "@/components/admin-page";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";

export const metadata = { title: "批注 · Inkwell" };
type Queue = {
  annotations: { id: number; content_title: string; content_kind: string; annotate_url: string; quote: string | null;
    comment: string; status_label: string; author_label: string; created_label: string }[];
  status_filter: string;
  open_count: number;
  addressed_count: number;
};

export default async function Page({ searchParams }: { searchParams: Search }) {
  const context = await resource<Queue>("annotations", searchParams);
  const { status_filter, annotations, open_count, addressed_count } = context.data;
  return <AdminPage context={context} title="批注">
    <nav className="flex flex-wrap gap-2" aria-label="批注状态">
      {([["open", "待处理 " + open_count], ["addressed", "已处理 " + addressed_count], ["all", "全部"]] as const).map(([status, label]) =>
        <Button key={status} variant={status_filter === status ? "secondary" : "ghost"} asChild>
          <a href={"/admin/annotations?status=" + status}>{label}</a>
        </Button>)}
    </nav>
    {!annotations.length && <p className="text-muted-foreground">没有符合条件的批注。</p>}
    {annotations.map((item) => <Card key={item.id}><CardContent className="grid gap-2">
      <a className="font-medium hover:underline" href={item.annotate_url}>{item.content_title}</a>
      <p className="text-xs text-muted-foreground">{item.content_kind} · {item.status_label} · {item.author_label} · {item.created_label}</p>
      {item.quote && <blockquote className="border-l-2 border-border pl-3 text-muted-foreground">{item.quote}</blockquote>}
      <p className="whitespace-pre-wrap">{item.comment}</p>
    </CardContent></Card>)}
  </AdminPage>;
}
