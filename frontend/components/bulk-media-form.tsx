"use client";

import { Button } from "@/components/ui/button";

export function BulkMediaForm({ csrf }: { csrf: string }) {
  return <form id="media-bulk" method="post" action="/admin/media/bulk-delete" onSubmit={(event) => {
    const selected = new FormData(event.currentTarget).getAll("id");
    if (selected.length === 0) {
      event.preventDefault();
      return;
    }
    if (!window.confirm("删除所选附件？引用这些附件的内容可能受影响。")) event.preventDefault();
  }}>
    <input type="hidden" name="_csrf" value={csrf} />
    <Button variant="outline" type="submit">删除所选附件</Button>
  </form>;
}
