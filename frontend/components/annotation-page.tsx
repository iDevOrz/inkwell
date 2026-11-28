import Script from "next/script";
import { notFound } from "next/navigation";
import { AdminPage, resource, type Search } from "@/components/admin-page";
import { Button } from "@/components/ui/button";
import { Textarea } from "@/components/ui/textarea";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { ConfirmForm } from "@/components/confirm-form";
import { AgentReviewHandoff } from "@/components/agent-review-handoff";
import { Mermaid } from "@/components/mermaid";

type Note = {
  id: number; kind: string; quote: string | null; prefix: string | null; suffix: string | null;
  start_offset: number | null; end_offset: number | null; author_label: string; comment: string;
  created_label: string; status: string; status_label: string;
  replies: { id: number; author_label: string; body: string; created_label: string; proposal_id: number | null }[];
};
type AnnotationData = {
  title: string; review_status: string; review_notes: string | null; html: string; has_mermaid: boolean; annotations: Note[];
  proposals: { id: number; title: string; status_label: string }[];
};

export async function AnnotationPage({ kind, id, searchParams }: { kind: string; id: string; searchParams: Search }) {
  if (!/^\d{1,16}$/.test(id)) notFound();
  const context = await resource<AnnotationData>("content/" + kind + "/" + id + "/annotate", searchParams);
  const { data, csrf } = context;
  const base = "/admin/" + kind + "/" + id;
  const create = base + "/annotations";
  return <AdminPage context={context} title="内容审阅">
    <div className="flex flex-wrap gap-2">
      <Button asChild variant="ghost"><a href="/admin/review">← 审阅列表</a></Button>
      <Button asChild variant="outline"><a href={base + "/edit"}>返回编辑</a></Button>
      <Button asChild variant="outline"><a href="#review-verdict">审阅结论</a></Button>
    </div>
    <h1 className="text-2xl font-semibold">{data.title}</h1>
    <div id="annotator" data-csrf={csrf} data-create-url={create} data-content-id={id}
      className="grid items-start gap-5 xl:grid-cols-[minmax(0,1fr)_24rem]">
      <Card><CardContent><div id="annotatable" className="article-body" dangerouslySetInnerHTML={{ __html: data.html }} /></CardContent></Card>
      <aside className="space-y-4">
        <AgentReviewHandoff key={base} contentId={id} endpoint={`/api/admin/content/${kind}/${id}/annotate`}
          openIds={data.annotations.filter((item) => item.status === "open").map((item) => item.id)}
          activity={JSON.stringify([data.annotations, data.proposals])} />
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
        {data.annotations.map((item) => <Card key={item.id} id={"annotation-" + item.id} className="annotation-item scroll-mt-4 target:ring-2 target:ring-ring" data-annotation-id={item.id}
          data-kind={item.kind} data-quote={item.quote ?? undefined} data-prefix={item.prefix ?? undefined}
          data-suffix={item.suffix ?? undefined} data-start={item.start_offset ?? undefined} data-end={item.end_offset ?? undefined}>
          <CardContent className="grid gap-3 text-sm">
            <p className="text-xs text-muted-foreground">{item.status_label} · {item.author_label} · {item.created_label}</p>
            {item.quote && <blockquote className="border-l-2 border-border pl-3 text-muted-foreground">{item.quote}</blockquote>}
            <p className="whitespace-pre-wrap">{item.comment}</p>
            {item.replies.map((reply) => <div key={reply.id} className="border-l border-border pl-3">
              <p className="text-xs text-muted-foreground">{reply.author_label} · {reply.created_label}</p><p className="whitespace-pre-wrap">{reply.body}</p>
              {reply.proposal_id != null && <a className="underline underline-offset-4" href={base + "/proposals/" + reply.proposal_id}>
                查看建议稿 #{reply.proposal_id}
              </a>}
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
    <section id="review-verdict" className="scroll-mt-4">
      <Card>
        <CardHeader><CardTitle>审阅结论</CardTitle></CardHeader>
        <CardContent className="grid gap-3">
          <p className="text-sm text-muted-foreground">当前状态 · {data.review_status}</p>
          <form method="post" action={"/admin/review/" + id} className="grid gap-3">
            <input type="hidden" name="_csrf" value={csrf} />
            <input type="hidden" name="return_to_content" value="1" />
            <Textarea name="notes" aria-label="审阅意见" rows={3} defaultValue={data.review_notes ?? ""} placeholder="审阅意见（可选）" />
            <div className="flex flex-wrap gap-2">
              <Button type="submit" name="verdict" value="approved">通过</Button>
              <Button type="submit" name="verdict" value="changes_requested" variant="outline">请求修改</Button>
              {kind !== "notes" && <Button type="submit" name="verdict" value="approve_and_publish" variant="outline">通过并发布</Button>}
            </div>
          </form>
        </CardContent>
      </Card>
    </section>
    <Button id="annotation-toolbar" type="button" className="is-hidden fixed z-30" size="sm">添加批注</Button>
    {data.has_mermaid && <Mermaid />}
    <Script src="/static/annotations.js?v=2" />
  </AdminPage>;
}
