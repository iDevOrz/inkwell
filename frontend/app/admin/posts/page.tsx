import { ContentListPage } from "@/components/content-list";

export default function Page({ searchParams }: { searchParams: Promise<Record<string, string | undefined>> }) {
  return <ContentListPage kind="posts" searchParams={searchParams} />;
}
