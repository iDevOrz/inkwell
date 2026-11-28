import { AdminPage, resource, type Search } from "@/components/admin-page";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";

export const metadata = { title: "内容审阅 · Inkwell" };

type Review = { reviews: { id: number; title: string; url: string; date: string; excerpt: string }[] };
type Note = { id: number; content_title: string; content_kind: string; annotate_url: string; quote: string | null;
  comment: string; status_label: string; author_label: string; created_label: string };
type Queue = { annotations: Note[]; status_filter: string; open_count: number; addressed_count: number };

export default async function Page({ searchParams }: { searchParams: Search }) {
  const params = await searchParams;
  const annotations = params.tab === "annotations";
  const active = annotations ? "annotations" : "review";
  const query = Promise.resolve(params);

  return annotations
    ? <AnnotationQueue context={await resource<Queue>("annotations", query, "/admin/review?tab=annotations")} />
    : <ReviewQueue context={await resource<Review>(active, query)} />;
}

function Tabs({ annotations = false }: { annotations?: boolean }) {
  return <nav className="flex flex-wrap gap-2" aria-label="内容审阅队列">
    <Button variant={annotations ? "ghost" : "secondary"} asChild>
      <a href="/admin/review" aria-current={annotations ? undefined : "page"}>待审阅</a>
    </Button>
    <Button variant={annotations ? "secondary" : "ghost"} asChild>
      <a href="/admin/review?tab=annotations" aria-current={annotations ? "page" : undefined}>待处理批注</a>
    </Button>
  </nav>;
}

function ReviewQueue({ context }: { context: Awaited<ReturnType<typeof resource<Review>>> }) {
  return <AdminPage context={context} title="内容审阅">
    <Tabs />
    {!context.data.reviews.length && <p className="text-muted-foreground">没有待审阅的内容。</p>}
    {context.data.reviews.map((item) => <Card key={item.id}>
      <CardContent className="flex flex-wrap items-center justify-between gap-4">
        <div className="min-w-0 flex-1">
          <a href={item.url} className="font-medium hover:underline">{item.title}</a>
          <p className="mt-1 text-sm text-muted-foreground">{item.date}{item.excerpt && " · " + item.excerpt}</p>
        </div>
        <Button size="sm" variant="outline" asChild><a href={item.url}>打开审阅</a></Button>
      </CardContent>
    </Card>)}
  </AdminPage>;
}

function AnnotationQueue({ context }: { context: Awaited<ReturnType<typeof resource<Queue>>> }) {
  const { annotations, status_filter, open_count, addressed_count } = context.data;
  const groups = new Map<string, Note[]>();
  for (const note of annotations) {
    const group = groups.get(note.annotate_url);
    if (group) group.push(note);
    else groups.set(note.annotate_url, [note]);
  }
  return <AdminPage context={context} title="内容审阅">
    <Tabs annotations />
    <nav className="flex flex-wrap gap-2" aria-label="批注状态">
      {([["open", "待处理 " + open_count], ["addressed", "已处理 " + addressed_count], ["all", "全部"]] as const).map(([status, label]) =>
        <Button key={status} variant={status_filter === status ? "outline" : "ghost"} size="sm" asChild>
          <a href={"/admin/review?tab=annotations&status=" + status} aria-current={status_filter === status ? "true" : undefined}>{label}</a>
        </Button>)}
    </nav>
    {!annotations.length && <p className="text-muted-foreground">没有符合条件的批注。</p>}
    {Array.from(groups, ([url, notes]) => <Card key={url}><CardContent className="grid gap-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <a className="font-medium hover:underline" href={url}>{notes[0].content_title}</a>
        <span className="text-xs text-muted-foreground">{notes[0].content_kind} · {notes.length} 条批注</span>
      </div>
      <ul className="divide-y divide-border">
        {notes.map((item) => <li key={item.id} className="grid gap-1 py-2 text-sm">
          <a href={url + "#annotation-" + item.id} className="whitespace-pre-wrap hover:underline">{item.comment}</a>
          {item.quote && <blockquote className="line-clamp-2 border-l-2 border-border pl-3 text-muted-foreground">{item.quote}</blockquote>}
          <p className="text-xs text-muted-foreground">{item.status_label} · {item.author_label} · {item.created_label}</p>
        </li>)}
      </ul>
    </CardContent></Card>)}
  </AdminPage>;
}
