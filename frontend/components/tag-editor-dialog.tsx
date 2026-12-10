"use client";

import Link from "next/link";
import { useRouter } from "next/navigation";
import { useEffect, useRef } from "react";
import { Field } from "@/components/form-fields";
import { Button } from "@/components/ui/button";

export type TagEditor = {
  id: number | null;
  name: string;
  slug: string;
  description: string | null;
};

export function TagEditorDialog({ editor, csrf }: { editor: TagEditor; csrf: string }) {
  const ref = useRef<HTMLDialogElement>(null);
  const router = useRouter();
  const path = "/admin/terms";
  const editing = editor.id !== null;

  useEffect(() => {
    const dialog = ref.current;
    if (!dialog) return;
    dialog.showModal();
    return () => dialog.close();
  }, []);

  return <dialog
    ref={ref}
    aria-labelledby="tag-editor-title"
    onCancel={(event) => {
      event.preventDefault();
      router.replace(path, { scroll: false });
    }}
    className="fixed inset-0 m-auto max-h-[calc(100%-2rem)] w-[calc(100%-2rem)] max-w-md overflow-y-auto rounded-xl border border-border bg-background p-6 text-foreground shadow-xl backdrop:bg-black/45"
  >
    <h2 id="tag-editor-title" className="mb-5 text-lg font-semibold">{editing ? "编辑标签" : "新建标签"}</h2>
    <form method="post" action={editing ? path + "/" + editor.id : path} className="grid gap-4">
      <input type="hidden" name="_csrf" value={csrf} />
      <Field label="名称" name="name" defaultValue={editor.name} autoFocus required />
      <Field label="缩略名" name="slug" defaultValue={editor.slug} placeholder={editing ? "留空保留原缩略名" : "留空自动生成"} />
      <Field label="描述" name="description" defaultValue={editor.description ?? ""} multiline={3} />
      <div className="mt-1 flex justify-end gap-2">
        <Button variant="outline" asChild><Link href={path} replace scroll={false}>取消</Link></Button>
        <Button type="submit">保存</Button>
      </div>
    </form>
  </dialog>;
}
