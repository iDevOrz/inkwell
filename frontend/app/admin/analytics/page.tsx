import { redirect } from "next/navigation";

export default async function AnalyticsRedirect({ searchParams }: {
  searchParams: Promise<Record<string, string | string[]>>;
}) {
  const query = new URLSearchParams({ tab: "content" });
  const params = await searchParams;
  for (const key of ["days", "traffic", "article", "tag"]) {
    const value = params[key];
    if (typeof value === "string") query.set(key, value);
  }
  redirect("/admin?" + query);
}
