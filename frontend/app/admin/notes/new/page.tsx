import { EditorPage } from "@/components/editor-page";
import type { Search } from "@/components/admin-page";

export default function Page({ searchParams }: { searchParams: Search }) {
  return <EditorPage kind="notes" searchParams={searchParams} />;
}
