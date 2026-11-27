import { AdminPage, resource, type Search } from "@/components/admin-page";
import { ConfirmForm } from "@/components/confirm-form";
import { Field } from "@/components/form-fields";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";

export const metadata = { title: "分类与标签 · Inkwell" };
type Term = { id: number; name: string; slug: string; description: string | null };
type Terms = { kind: "category" | "tag"; terms: { term: Term; count: number }[]; editing: Term | null };

export default async function Page({ searchParams }: { searchParams: Search }) {
  const context = await resource<Terms>("terms", searchParams);
  const { kind, terms, editing } = context.data;
  const path = "/admin/terms";
  const filtered = path + "?status=" + kind;
  const label = kind === "category" ? "分类" : "标签";
  return <AdminPage context={context} title="分类与标签">
    <nav className="flex gap-2" aria-label="类型">
      <Button variant={kind === "category" ? "secondary" : "ghost"} asChild><a href={path + "?status=category"}>分类</a></Button>
      <Button variant={kind === "tag" ? "secondary" : "ghost"} asChild><a href={path + "?status=tag"}>标签</a></Button>
    </nav>
    <Card>
      <CardHeader><CardTitle>{editing ? "编辑" : "新建"}{label}</CardTitle></CardHeader>
      <CardContent>
        <form method="post" action={editing ? path + "/" + editing.id : path} className="grid max-w-xl gap-4">
          <input type="hidden" name="_csrf" value={context.csrf} />
          <input type="hidden" name="kind" value={kind} />
          <Field label="名称" name="name" defaultValue={editing?.name} required />
          <Field label="缩略名" name="slug" defaultValue={editing?.slug} />
          <Field label="描述" name="description" defaultValue={editing?.description ?? ""} multiline={2} />
          <div className="flex gap-2"><Button type="submit">保存</Button>{editing && <Button variant="outline" asChild><a href={filtered}>取消</a></Button>}</div>
        </form>
      </CardContent>
    </Card>
    <Card><CardContent>
      <ul className="divide-y divide-border">
        {terms.map(({ term, count }) => <li className="flex flex-wrap items-center justify-between gap-2 py-3" key={term.id}>
          <div><p className="font-medium">{term.name} <span className="text-sm text-muted-foreground">{count} 篇</span></p><p className="text-sm text-muted-foreground">{term.slug}</p></div>
          <div className="flex gap-2">
            <Button variant="ghost" size="sm" asChild><a href={filtered + "&edit=" + term.id}>编辑</a></Button>
            <ConfirmForm csrf={context.csrf} path={path + "/" + term.id + "/delete"} label="删除" message={"删除此" + label + "？"} />
          </div>
        </li>)}
      </ul>
    </CardContent></Card>
  </AdminPage>;
}
