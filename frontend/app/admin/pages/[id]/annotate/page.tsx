import { AnnotationPage } from "@/components/annotation-page";
import type { Search } from "@/components/admin-page";

export default async function Page({ params, searchParams }: { params: Promise<{ id: string }>; searchParams: Search }) {
  return <AnnotationPage kind="pages" id={(await params).id} searchParams={searchParams} />;
}
