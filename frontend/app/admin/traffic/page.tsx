import { redirect } from "next/navigation";

// Preserve bookmarks for the former standalone traffic page.
export default async function TrafficRedirect({ searchParams }: {
  searchParams: Promise<Record<string, string | string[]>>;
}) {
  const query = new URLSearchParams();
  for (const [key, value] of Object.entries(await searchParams)) {
    if (typeof value === "string") query.set(key, value);
  }
  redirect(query.size ? "/admin?" + query : "/admin");
}
