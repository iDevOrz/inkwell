import { DiffPage } from "@/components/diff-page";
import type { Search } from "@/components/admin-page";

export default async function Page({ params, searchParams }: { params: Promise<{ id: string; entry: string }>; searchParams: Search }) {
  return <DiffPage kind="pages" mode="proposals" {...await params} searchParams={searchParams} />;
}
