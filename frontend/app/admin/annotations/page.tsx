import { redirect } from "next/navigation";
import type { Search } from "@/components/admin-page";

export default async function Page({ searchParams }: { searchParams: Search }) {
  const params = await searchParams;
  const query = new URLSearchParams({ tab: "annotations" });
  for (const key of ["status", "notice", "error"]) {
    if (typeof params[key] === "string") query.set(key, params[key]);
  }
  redirect("/admin/review?" + query);
}
