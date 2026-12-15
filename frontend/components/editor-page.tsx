import { notFound } from "next/navigation";
import { AdminPage, resource, type Search } from "@/components/admin-page";
import { ConfirmForm } from "@/components/confirm-form";
import { Field, SelectField } from "@/components/form-fields";
import { MarkdownEditor } from "@/components/markdown-editor";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";

type Option = { value: string; label: string; selected: boolean };
type Link = { title: string; href: string | null };
type Editor = {
  heading: string;
  link_prefix?: string;
  id: number | null;
  item: { author: string; created: string; updated: string; published: string; url: string; backlinks: Link[]; outgoing: Link[] } | null;
  form: {
    title: string; body: string; slug: string; expected_updated_at: number | null; excerpt: string;
    published_at: string; page_order: string; custom_fields: string; tags: string;
    status: string; visibility: string; review_status: string; review_notes: string; allow_comments: boolean;
  };
  tags: { id: number; name: string; input_value?: string }[];
  statuses: Option[];
  visibilities: Option[];
  reviews: Option[];
  revisions: { id: number; title: string; actor: string; note: string; created_label: string }[];
  proposals: { id: number; title: string; status_label: string }[];
  promoted: { id: number; title: string } | null;
  source_note: { id: number; title: string } | null;
};

export async function EditorPage({ kind, id, searchParams }: {
  kind: "posts" | "pages" | "notes";
  id?: string;
  searchParams: Search;
}) {
  if (id !== undefined && !/^\d{1,16}$/.test(id)) notFound();
  const context = await resource<Editor>("content/" + kind + (id ? "/" + id + "/edit" : "/new"), searchParams);
  const { data, csrf } = context;
  const f = data.form;
  const prefix = "/admin/" + kind;
  const path = prefix + (id ? "/" + id : "");
  return <AdminPage fullWidth context={context} title={(id ? "编辑" : "新建") + data.heading}>
    <Button variant="ghost" asChild><a href={prefix}>← 返回{data.heading}列表</a></Button>
    <div className="mx-auto w-full max-w-[96rem] @container">
      <div className={`grid min-w-0 grid-cols-1 items-start gap-4 ${id && data.item ? "@min-[70rem]:grid-cols-[minmax(0,1fr)_17rem]" : ""}`}>
      <Card className="min-w-0">
        <CardContent className="min-w-0 px-3 sm:px-5">
          <form action={path} method="post" className="grid min-w-0 grid-cols-1 gap-5 [&_label]:min-w-0 [&_select]:min-w-0">
            <input type="hidden" name="_csrf" value={csrf} />
            {f.expected_updated_at != null && <input type="hidden" name="expected_updated_at" value={f.expected_updated_at} />}
            <Field label="标题" name="title" defaultValue={f.title} required />
            {kind === "notes" ? <Field label="缩略名" name="slug" defaultValue={f.slug} placeholder="留空自动生成" /> :
              <label className="grid grid-cols-1 gap-2 text-sm font-medium">
                {kind === "posts" ? "文章链接" : "页面链接"}
                <span className="flex min-w-0 items-center rounded-md border border-input focus-within:ring-2 focus-within:ring-ring/50">
                  <span className="shrink-0 border-r bg-muted px-2 py-2 font-mono text-xs text-muted-foreground">
                    {data.link_prefix ?? data.item?.url.slice(0, data.item.url.lastIndexOf("/") + 1)}
                  </span>
                  <input name="slug" defaultValue={f.slug} autoCapitalize="none" spellCheck={false}
                    placeholder={id ? "留空保留原链接" : "留空自动生成"} className="min-w-0 flex-1 px-3 py-2 font-normal outline-none" />
                </span>
              </label>}
            <div className="grid min-w-0 grid-cols-1 gap-2"><h2 className="text-sm font-medium">正文</h2><MarkdownEditor initial={f.body} /></div>
            <Field label="摘要" name="excerpt" defaultValue={f.excerpt} multiline={3} />
            <Field label="标签" name="tags" defaultValue={f.tags} hint="用逗号分隔。名称有逗号时，用双引号括起来。" list="editor-tags" />
            <datalist id="editor-tags">{data.tags.map((tag) => <option value={tag.input_value ?? tag.name} key={tag.id} />)}</datalist>
            <div className="grid grid-cols-1 gap-4 @min-[34rem]:grid-cols-3">
              <Options label="状态" name="status" value={f.status} items={data.statuses.filter((option) => option.value !== "trash")} />
              <Options label="可见性" name="visibility" value={f.visibility} items={data.visibilities} />
              <Options label="Review 状态" name="review_status" value={f.review_status} items={data.reviews} />
            </div>
            <label className="flex items-center gap-2 text-sm"><input type="checkbox" name="allow_comments" value="1" defaultChecked={f.allow_comments} />允许评论</label>
            {kind !== "notes" && <>
              <Field label="发布时间（站点时区）" name="published_at" type="datetime-local" step={1} defaultValue={f.published_at} />
              {kind === "pages" && <Field label="页面排序（小的在前）" name="page_order" type="number" step={1} defaultValue={f.page_order} />}
              <Field label="自定义字段（JSON 对象）" name="custom_fields" defaultValue={f.custom_fields} multiline={3} />
            </>}
            <Field label="Review 备注" name="review_notes" defaultValue={f.review_notes} multiline={3} />
            <div className="flex flex-wrap gap-2">
              <Button name="action" value="save" type="submit">保存更改</Button>
              {kind !== "notes" && <Button name="action" value="publish" type="submit" variant="outline">发布</Button>}
              <Button name="action" value="submit_review" type="submit" variant="outline">提交审阅</Button>
              {id && <Button variant="ghost" asChild><a href={path + "/annotate"}>划词批注</a></Button>}
            </div>
          </form>
        </CardContent>
      </Card>
      {id && data.item && <aside className="grid min-w-0 grid-cols-1 gap-4 [overflow-wrap:anywhere]">
        <SideCard title="内容信息">
          <p>{data.item.author}</p><p>创建 {data.item.created}</p><p>更新 {data.item.updated}</p>
          {data.item.published && <p>发布 {data.item.published}</p>}
          {kind !== "notes" && <a className="underline" href={data.item.url} target="_blank" rel="noreferrer">查看公开页面 ↗</a>}
        </SideCard>
        {kind === "notes" && <SideCard title="笔记发布">
          {data.promoted ? <>
            <a className="underline" href={"/admin/posts/" + data.promoted.id + "/edit"}>{data.promoted.title}</a>
            <ConfirmForm path={path + "/promote"} csrf={csrf} label="同步最新内容到文章" fields={{ sync: "1" }} />
          </> : <form method="post" action={path + "/promote"} className="grid gap-3">
            <input type="hidden" name="_csrf" value={csrf} />
            <Field label="文章标题" name="title" defaultValue={f.title} />
            <Field label="文章缩略名" name="slug" defaultValue={f.slug} />
            <SelectField label="发布状态" name="status"><option value="draft">草稿</option><option value="published">直接发布</option></SelectField>
            <Button type="submit">转为文章</Button>
          </form>}
        </SideCard>}
        {data.source_note && <SideCard title="来源笔记"><a className="underline" href={"/admin/notes/" + data.source_note.id + "/edit"}>{data.source_note.title}</a></SideCard>}
        <LinkCard title="反向链接" items={data.item.backlinks} />
        <LinkCard title="出链" items={data.item.outgoing} />
        <LinkCard title="修改建议" items={data.proposals.map((item) => ({ title: item.title + " · " + item.status_label, href: path + "/proposals/" + item.id }))} />
        <LinkCard title="修订历史" items={data.revisions.map((item) => ({ title: item.created_label + " · " + item.title, href: path + "/revisions/" + item.id }))} />
      </aside>}
      </div>
    </div>
  </AdminPage>;
}

function Options({ label, name, value, items }: { label: string; name: string; value: string; items: Option[] }) {
  return <SelectField label={label} name={name} defaultValue={value}>
    {items.map((item) => <option key={item.value} value={item.value}>{item.label}</option>)}
  </SelectField>;
}

function LinkCard({ title, items }: { title: string; items: Link[] }) {
  if (!items.length) return null;
  return <SideCard title={title}><ul className="grid gap-2">
    {items.map((item, i) => <li key={i}>{item.href ? <a className="underline" href={item.href}>{item.title}</a> : item.title + "（未创建）"}</li>)}
  </ul></SideCard>;
}

function SideCard({ title, children }: { title: string; children: React.ReactNode }) {
  return <Card><CardHeader><CardTitle>{title}</CardTitle></CardHeader><CardContent className="grid gap-2 text-sm">{children}</CardContent></Card>;
}
