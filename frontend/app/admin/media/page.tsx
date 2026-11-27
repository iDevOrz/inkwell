import { AdminPage, resource, type Search } from "@/components/admin-page";
import { BulkMediaForm } from "@/components/bulk-media-form";
import { ConfirmForm } from "@/components/confirm-form";
import { CopyLink } from "@/components/copy-link";
import { Field } from "@/components/form-fields";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";

export const metadata = { title: "媒体库 · Inkwell" };
type Media = { id: number; original_name: string; mime: string; url: string; size_label: string; created_label: string;
  references: { content_id: number; title: string; kind: string }[] };

export default async function Page({ searchParams }: { searchParams: Search }) {
  const context = await resource<Media[]>("media", searchParams);
  return <AdminPage context={context} title="媒体库">
    <Card>
      <CardHeader><CardTitle>上传文件</CardTitle></CardHeader>
      <CardContent>
        <form method="post" action="/admin/media" encType="multipart/form-data" className="flex flex-wrap items-end gap-3">
          <input type="hidden" name="_csrf" value={context.csrf} />
          <Field label="选择文件" type="file" name="file" required />
          <Button type="submit">上传</Button>
        </form>
      </CardContent>
    </Card>
    {context.data.length > 0 && <BulkMediaForm csrf={context.csrf} />}
    {context.data.length === 0 && <p className="text-muted-foreground">媒体库还是空的。</p>}
    <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
      {context.data.map((item) => <Card key={item.id}>
        <CardHeader><CardTitle className="break-all"><a href={item.url} target="_blank" rel="noreferrer">{item.original_name}</a></CardTitle></CardHeader>
        <CardContent className="grid gap-3">
          {item.mime.startsWith("image/") && <a href={item.url} target="_blank" rel="noreferrer">
            <img className="h-36 w-full rounded-md bg-muted object-contain" src={item.url} alt={item.original_name} loading="lazy" />
          </a>}
          <p className="text-xs text-muted-foreground">{item.size_label} · {item.created_label}</p>
          {item.references.length > 0 && <details>
            <summary className="cursor-pointer text-sm">引用内容（{item.references.length}）</summary>
            <ul className="grid gap-1 pt-2 text-sm">
              {item.references.map((ref) => <li key={ref.content_id}><a className="underline" href={"/admin/" + ref.kind + "s/" + ref.content_id + "/edit"}>{ref.title}</a></li>)}
            </ul>
          </details>}
          <div className="flex flex-wrap items-center gap-2">
            <label className="flex items-center gap-2 text-sm"><input type="checkbox" name="id" value={item.id} form="media-bulk" />选择</label>
            <CopyLink href={item.url} />
            <ConfirmForm path={"/admin/media/" + item.id + "/delete"} csrf={context.csrf} label="删除" message="删除这个文件？" />
          </div>
        </CardContent>
      </Card>)}
    </div>
  </AdminPage>;
}
