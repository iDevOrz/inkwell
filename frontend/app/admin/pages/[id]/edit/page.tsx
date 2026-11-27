import { EditorPage } from "@/components/editor-page";
import type { Search } from "@/components/admin-page";

export default async function Page({ params, searchParams }: { params: Promise<{ id: string }>; searchParams: Search }) {
  return <EditorPage kind="pages" id={(await params).id} searchParams={searchParams} />;
}
