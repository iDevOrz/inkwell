import Script from "next/script";
import { notFound } from "next/navigation";
import { AdminPage, resource, type Search } from "@/components/admin-page";
import { Button } from "@/components/ui/button";
import { Textarea } from "@/components/ui/textarea";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { ConfirmForm } from "@/components/confirm-form";
import { Mermaid } from "@/components/mermaid";

type Note = {
  id: number; kind: string; quote: string | null; prefix: string | null; suffix: string | null;
  start_offset: number | null; end_offset: number | null; author_label: string; comment: string;
  created_label: string; status: string; status_label: string;
  replies: { id: number; author_label: string; body: string; created_label: string }[];
};
type AnnotationData = {
  title: string; html: string; has_mermaid: boolean; annotations: Note[];
  proposals: { id: number; title: string; status_label: string }[];
};

export async function AnnotationPage({ kind, id, searchParams }: { kind: string; id: string; searchParams: Search }) {
  if (!/^\d{1,16}$/.test(id)) notFound();
  const context = await resource<AnnotationData>("content/" + kind + "/" + id + "/annotate", searchParams);
  const { data, csrf } = context;
  const base = "/admin/" + kind + "/" + id;
  const create = base + "/annotations";
  return <AdminPage context={context} title="划词批注">
    <Button asChild variant="ghost"><a href={base + "/edit"}>← 返回编辑</a></Button>
    <h1 className="text-2xl font-semibold">{data.title}</h1>
    <div id="annotator" data-csrf={csrf} data-create-url={create} data-content-id={id}
      className="grid items-start gap-5 xl:grid-cols-[minmax(0,1fr)_24rem]">
      <Card><CardContent><div id="annotatable" className="article-body" dangerouslySetInnerHTML={{ __html: data.html }} /></CardContent></Card>
      <aside className="space-y-4">
        <Card>
          <CardHeader><CardTitle>添加批注</CardTitle></CardHeader>
          <CardContent className="space-y-4">
            <form method="post" action={create} className="grid gap-3">
              <input type="hidden" name="_csrf" value={csrf} />
              <input type="hidden" name="kind" value="general" />
              <Textarea aria-label="整篇批注" name="comment" rows={3} placeholder="写下针对整篇内容的批注" required />
              <Button className="justify-self-start" type="submit">添加整篇批注</Button>
            </form>
            <form id="inline-annotation-form" method="post" action={create} className="is-hidden grid gap-3 border-t border-border pt-4">
              <input type="hidden" name="_csrf" value={csrf} />
              <input type="hidden" name="kind" value="inline" />
              {["quote", "prefix", "suffix", "start_offset", "end_offset"].map((name) =>
                <input key={name} type="hidden" name={name} id={"annotation-" + name.replace("_offset", "")} />)}
              <blockquote id="selected-quote" className="border-l-2 border-border pl-3 text-sm" />
              <Textarea id="annotation-comment" aria-label="划词批注" name="comment" rows={3} required />
              <div className="flex gap-2"><Button type="submit">保存划词批注</Button><Button id="annotation-cancel" type="button" variant="outline">取消</Button></div>
            </form>
          </CardContent>
        </Card>
        {data.annotations.map((item) => <Card key={item.id} className="annotation-item" data-annotation-id={item.id}
          data-kind={item.kind} data-quote={item.quote ?? undefined} data-prefix={item.prefix ?? undefined}
          data-suffix={item.suffix ?? undefined} data-start={item.start_offset ?? undefined} data-end={item.end_offset ?? undefined}>
          <CardContent className="grid gap-3 text-sm">
            <p className="text-xs text-muted-foreground">{item.status_label} · {item.author_label} · {item.created_label}</p>
            {item.quote && <blockquote className="border-l-2 border-border pl-3 text-muted-foreground">{item.quote}</blockquote>}
            <p className="whitespace-pre-wrap">{item.comment}</p>
            {item.replies.map((reply) => <div key={reply.id} className="border-l border-border pl-3">
              <p className="text-xs text-muted-foreground">{reply.author_label} · {reply.created_label}</p><p className="whitespace-pre-wrap">{reply.body}</p>
            </div>)}
            <form method="post" action={"/admin/annotations/" + item.id + "/reply"} className="grid gap-2">
              <input type="hidden" name="_csrf" value={csrf} />
              <Textarea name="body" aria-label="回复批注" rows={2} placeholder="回复或说明改了什么" required />
              <Button type="submit" size="sm" variant="outline" className="justify-self-start">回复</Button>
            </form>
            <ConfirmForm path={"/admin/annotations/" + item.id + (item.status === "resolved" ? "/reopen" : "/resolve")}
              csrf={csrf} label={item.status === "resolved" ? "重新打开" : "确认解决"} />
          </CardContent>
        </Card>)}
        {data.proposals.length > 0 && <Card><CardHeader><CardTitle>修改建议</CardTitle></CardHeader><CardContent className="grid gap-2">
          {data.proposals.map((proposal) => <a key={proposal.id} className="hover:underline" href={base + "/proposals/" + proposal.id}>{proposal.title} · {proposal.status_label}</a>)}
        </CardContent></Card>}
      </aside>
    </div>
    <Button id="annotation-toolbar" type="button" className="is-hidden fixed z-30" size="sm">添加批注</Button>
    {data.has_mermaid && <Mermaid />}
    <Script src="/static/annotations.js?v=1" />
  </AdminPage>;
}
