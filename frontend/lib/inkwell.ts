import { cache } from "react";
import { cookies } from "next/headers";
import { notFound, redirect } from "next/navigation";

const apiOrigin = process.env.INKWELL_API_ORIGIN ?? "http://127.0.0.1:38082";

export type Heading = { id: string; label: string; level: number };
type Term = { id: number; slug: string; name: string };
type ArticleLink = { title: string; path: string };

type Article = {
  id: number;
  is_public: boolean;
  is_post: boolean;
  title: string;
  description: string;
  canonical: string;
  path: string;
  html: string;
  site_title: string;
  site_description: string;
  avatar_url: string;
  year: string;
  icp_number: string;
  footer_text: string;
  published_label: string;
  reading_minutes: number;
  tags: Term[];
  has_mermaid: boolean;
  headings: Heading[];
  comments: { id: number; author: string; body: string; date: string; depth: number }[];
  allow_comments: boolean;
  require_email: boolean;
  require_url: boolean;
  older: ArticleLink | null;
  newer: ArticleLink | null;
};

export type Day = { label: string; views: number; covered: boolean; today: boolean };
export type Traffic = "readers" | "all" | "bots";
type Report = {
  traffic: Traffic;
  timezone_offset: number;
  recent_visits: {
    id: number;
    visited_at: number;
    title: string;
    source: string;
    ip: string | null;
    is_bot: boolean;
    browser: string | null;
    platform: string | null;
    device: string | null;
  }[] | null;
  days: number;
  article: number | null;
  article_title: string;
  tag: number | null;
  tags: Pick<Term, "id" | "name">[];
  total: number;
  site_share?: [number, number] | null;
  complete_change: number | null;
  first_day: string | null;
  active_articles: number;
  attributed_views: number;
  clients: { dimension: "browser" | "platform" | "device"; label: string; views: number }[];
  chart: Day[];
  articles: { id: number; title: string; views: number }[];
  sources: { source: string; views: number }[];
};

export const article = cache(async (slug: string, kind: "articles" | "pages"): Promise<Article> => {
  const cookie = sessionCookies(await cookies());
  const response = await fetch(new URL("/api/public/" + kind + "/" + encodeURIComponent(slug), apiOrigin), { headers: { cookie }, cache: "no-store" });
  if (response.status === 404) notFound();
  if (!response.ok) throw new Error(`Article API failed (${response.status})`);
  return response.json();

});

export async function analytics(query: URLSearchParams): Promise<{
  data: Report;
  site_title: string;
  user: { id: number; display_name: string; role: string };
  sidebarOpen: boolean;
  csrf: string;
}> {
  const jar = await cookies();
  const cookie = sessionCookies(jar);
  const url = new URL("/api/admin/analytics", apiOrigin);
  url.search = query.toString();
  const response = await fetch(url, { headers: { cookie }, cache: "no-store" });
  if (response.status === 401) redirect("/admin/login?next=" + encodeURIComponent("/admin?tab=content&" + query));
  if (response.status === 403) redirect("/admin");
  if (!response.ok) throw new Error(`Analytics API failed (${response.status})`);
  return { ...await response.json(), sidebarOpen: jar.get("sidebar_state")?.value !== "false" };
}

export type TimelineEntry = {
  year: string | null;
  url: string;
  post: { id: number; title: string; published_label: string; published_month_day: string };
};

export type Timeline = {
  title: string;
  description: string;
  avatar_url: string;
  icp_number: string;
  footer_text: string;
  quote: string | null;
  year: string;
  canonical: string;
  total: number;
  timeline: TimelineEntry[];
  more: { before_ts: number; before_id: number; last_year: string } | null;
};

export const timeline = cache(async (query: string, all = false): Promise<Timeline> => {
  const url = new URL(all ? "/api/public/timeline/all" : "/api/public/timeline", apiOrigin);
  url.search = query;
  const response = await fetch(url, { cache: "no-store" });
  if (!response.ok) throw new Error(`Timeline API failed (${response.status})`);
  return response.json();
});

type Listing = {
  title: string;
  description: string | null;
  site_title: string;
  avatar_url: string;
  year: string;
  icp_number: string;
  footer_text: string;
  canonical: string;
  posts: { id: number; title: string; path: string; date: string; excerpt: string }[];
  pagination: { prev_url: string | null; next_url: string | null; current: number; total_pages: number };
};

export const listing = cache(async (route: string, query: string): Promise<Listing> => {
  const url = new URL("/api/public/" + route, apiOrigin);
  url.search = query;
  const response = await fetch(url, { cache: "no-store" });
  if (response.status === 404 || response.status === 400) notFound();
  if (!response.ok) throw new Error(`Listing API failed (${response.status})`);
  return response.json();
});

function sessionCookies(jar: Awaited<ReturnType<typeof cookies>>) {
  return ["inkwell_session", "typecho_session"].flatMap((name) => {
    const value = jar.get(name)?.value;
    return value ? [name + "=" + encodeURIComponent(value)] : [];
  }).join("; ");
}

export type AdminContext = {
  site_title: string;
  user: { id: number; display_name: string; role: string };
  csrf: string;
  sidebarOpen: boolean;
};

export async function adminData<T>(apiPath: string, returnPath: string, forbiddenPath = "/"): Promise<T & AdminContext> {
  const jar = await cookies();
  const response = await fetch(new URL("/api/admin/" + apiPath, apiOrigin), {
    headers: { cookie: sessionCookies(jar) }, cache: "no-store", redirect: "manual",
  });
  if (response.status === 401 || response.status === 303) {
    redirect("/admin/login?next=" + encodeURIComponent(returnPath));
  }
  if (response.status === 403) redirect(forbiddenPath);
  if (response.status === 404) notFound();
  if (!response.ok) throw new Error(`Admin API failed (${response.status})`);
  return { ...await response.json(), sidebarOpen: jar.get("sidebar_state")?.value !== "false" };
}
