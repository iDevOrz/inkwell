import { notFound } from "next/navigation";
import { AdminPage, resource, type Search } from "@/components/admin-page";
import { Field } from "@/components/form-fields";
import { Mermaid } from "@/components/mermaid";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";

type Diff = {
  old_title: string; new_title: string; html?: string; has_mermaid?: boolean;
  lines: { kind: string; old_no: number | null; new_no: number | null; text: string }[];
  proposal?: { id: number; version: number; is_proposed: boolean; status_label: string; summary: string; decision_note: string };
  revision?: { actor: string; note: string; created_label: string };
};

export async function DiffPage({ kind, id, entry, mode, searchParams }: {
  kind: string; id: string; entry: string; mode: "proposals" | "revisions"; searchParams: Search;
}) {
  if (![id, entry].every((value) => /^\d{1,16}$/.test(value))) notFound();
  const context = await resource<Diff>("content/" + kind + "/" + id + "/" + mode + "/" + entry, searchParams);
  const { data, csrf } = context;
  const base = "/admin/" + kind + "/" + id;
  const action = base + "/proposals/" + entry;
  return <AdminPage context={context} title={mode === "proposals" ? "修改建议" : "修订差异"}>
    <div className="flex flex-wrap gap-2">
      <Button variant="ghost" asChild><a href={base + "/edit"}>← 返回编辑</a></Button>
      {mode === "proposals" && <Button variant="ghost" asChild><a href={base + "/annotate"}>查看批注</a></Button>}
    </div>
    <Card>
      <CardHeader><CardTitle>{data.new_title}</CardTitle></CardHeader>
      <CardContent className="grid gap-3 text-sm">
        {data.old_title !== data.new_title && <p className="text-muted-foreground">原标题 · {data.old_title || "无"}</p>}
        {data.revision && <p>{data.revision.created_label} · {data.revision.actor} · {data.revision.note}</p>}
        {data.proposal && <p>{data.proposal.status_label} · {data.proposal.summary} {data.proposal.decision_note}</p>}
        {data.proposal?.is_proposed && <div className="grid gap-3 sm:grid-cols-2">
          <form action={action + "/apply"} method="post" className="grid gap-2">
            <input type="hidden" name="_csrf" value={csrf} />
            <input type="hidden" name="version" value={data.proposal.version} />
            <label className="flex items-center gap-2"><input type="checkbox" name="force" value="1" />强制应用（忽略文章后续改动）</label>
            <Button type="submit" className="justify-self-start">应用修改</Button>
          </form>
          <form action={action + "/reject"} method="post" className="grid gap-2">
            <input type="hidden" name="_csrf" value={csrf} />
            <Field label="拒绝原因（可选）" name="note" />
            <Button type="submit" variant="outline" className="justify-self-start">拒绝</Button>
          </form>
        </div>}
      </CardContent>
    </Card>
    <Card>
      <CardHeader><CardTitle>正文差异</CardTitle></CardHeader>
      <CardContent className="overflow-auto">
        <table className="w-full font-mono text-xs" aria-label="逐行差异"><tbody>
          {data.lines.map((line, i) => <tr key={i} className={line.kind === "insert" ? "bg-emerald-500/15" : line.kind === "delete" ? "bg-red-500/15" : ""}>
            <td className="w-9 px-1 text-right text-muted-foreground">{line.old_no}</td>
            <td className="w-9 px-1 text-right text-muted-foreground">{line.new_no}</td>
            <td className="whitespace-pre px-2">{line.text}</td>
          </tr>)}
        </tbody></table>
      </CardContent>
    </Card>
    {data.html && <Card><CardHeader><CardTitle>修改预览</CardTitle></CardHeader>
      <CardContent><div className="article-body" dangerouslySetInnerHTML={{ __html: data.html }} /></CardContent>
    </Card>}
    {data.has_mermaid && <Mermaid />}
  </AdminPage>;
}
