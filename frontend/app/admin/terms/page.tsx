import Link from "next/link";
import { Plus } from "lucide-react";
import { AdminPage, resource, type Search } from "@/components/admin-page";
import { ConfirmForm } from "@/components/confirm-form";
import { TagEditorDialog, type TagEditor } from "@/components/tag-editor-dialog";
import { Button } from "@/components/ui/button";

export const metadata = { title: "标签 · Inkwell" };
type Tag = { id: number; name: string; slug: string; description: string | null };
type Tags = { terms: { term: Tag; count: number }[]; editor: TagEditor | null };

export default async function Page({ searchParams }: { searchParams: Search }) {
  const context = await resource<Tags>("terms", searchParams);
  const { terms, editor } = context.data;
  const path = "/admin/terms";

  return <AdminPage context={context} title="标签" fullWidth actions={
    <Button asChild size="sm">
      <Link href={path + "?status=new"} aria-haspopup="dialog" scroll={false}>
        <Plus aria-hidden="true" />新建标签
      </Link>
    </Button>
  }>
    <div className="overflow-x-auto rounded-lg border border-border bg-card text-card-foreground">
      <table className="w-full min-w-[30rem] text-left text-sm" aria-label="标签列表">
        <thead className="border-b border-border bg-muted/50 text-muted-foreground">
          <tr>
            <th scope="col" className="px-4 py-3 font-medium">名称</th>
            <th scope="col" className="px-4 py-3 font-medium">缩略名</th>
            <th scope="col" className="w-px whitespace-nowrap px-4 py-3 text-right font-medium">内容数</th>
            <th scope="col" className="w-px px-4 py-3 text-right font-medium">操作</th>
          </tr>
        </thead>
        <tbody className="divide-y divide-border">
          {terms.map(({ term, count }) => <tr key={term.id} className="hover:bg-muted/30">
            <th scope="row" className="px-4 py-3 align-middle font-medium">
              <span className="break-all">{term.name}</span>
              {term.description && <p className="mt-1 whitespace-pre-wrap break-words font-normal text-muted-foreground">{term.description}</p>}
            </th>
            <td className="break-all px-4 py-3 text-muted-foreground">{term.slug}</td>
            <td className="px-4 py-3 text-right tabular-nums">{count}</td>
            <td className="px-4 py-3">
              <div className="flex items-center justify-end gap-1">
                <Button variant="ghost" size="sm" asChild>
                  <Link href={path + "?edit=" + term.id} aria-label={"编辑 " + term.name} aria-haspopup="dialog" scroll={false}>编辑</Link>
                </Button>
                <ConfirmForm csrf={context.csrf} path={path + "/" + term.id + "/delete"} label="删除" message={`删除「${term.name}」？使用此标签的内容也会移除这个标签。`} />
              </div>
            </td>
          </tr>)}
          {terms.length === 0 && <tr>
            <td colSpan={4} className="px-4 py-16 text-center text-muted-foreground">还没有标签</td>
          </tr>}
        </tbody>
      </table>
    </div>
    {editor && <TagEditorDialog key={editor.id ?? "new"} editor={editor} csrf={context.csrf} />}
  </AdminPage>;
}
