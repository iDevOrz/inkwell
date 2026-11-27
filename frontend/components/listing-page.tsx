import type { Metadata } from "next";
import { SiteFooter } from "@/components/site-footer";
import { SiteHeader } from "@/components/site-header";
import { Button } from "@/components/ui/button";
import { listing } from "@/lib/inkwell";

type Props<T> = {
  params: Promise<T>;
  searchParams: Promise<{ page?: string; q?: string }>;
};

export function listingRoute<T>(toRoute: (params: T) => string, noindex = false) {
  async function get({ params, searchParams }: Props<T>) {
    const { page, q } = await searchParams;
    const query = new URLSearchParams();
    if (typeof page === "string" && /^\d{1,10}$/.test(page)) query.set("page", page);
    if (typeof q === "string") query.set("q", q);
    return listing(toRoute(await params), query.toString());
  }

  async function generateMetadata(props: Props<T>): Promise<Metadata> {
    const data = await get(props);
    return {
      title: data.title + " · " + data.site_title,
      description: data.description ?? undefined,
      alternates: { canonical: data.canonical },
      robots: noindex ? { index: false } : undefined,
    };
  }

  async function Page(props: Props<T>) {
    const data = await get(props);
    return (
      <div className="flex min-h-screen flex-col">
        <SiteHeader title={data.site_title} avatar={data.avatar_url} />
        <main className="mx-auto w-full max-w-4xl flex-1 px-5 py-10">
          <h1 className="mb-2 text-3xl font-semibold tracking-tight">{data.title}</h1>
          {data.description && <p className="text-muted-foreground">{data.description}</p>}
          {data.posts.length === 0 && <p className="mt-8 text-muted-foreground">暂无文章。</p>}
          <ol className="mt-6 divide-y divide-border">
            {data.posts.map((post) => (
              <li key={post.id} className="py-4">
                <time className="text-xs text-muted-foreground">{post.date}</time>
                <h2 className="text-lg font-medium"><a href={post.path} className="hover:underline">{post.title}</a></h2>
                <p className="mt-1 text-sm text-muted-foreground">{post.excerpt}</p>
              </li>
            ))}
          </ol>
          <nav aria-label="分页" className="mt-6 flex items-center gap-3">
            {data.pagination.prev_url && <Button variant="outline" asChild><a href={data.pagination.prev_url}>上一页</a></Button>}
            {data.pagination.total_pages > 1 && <span className="text-sm">{data.pagination.current} / {data.pagination.total_pages}</span>}
            {data.pagination.next_url && <Button variant="outline" asChild><a href={data.pagination.next_url}>下一页</a></Button>}
          </nav>
        </main>
        <SiteFooter year={data.year} icp={data.icp_number} text={data.footer_text} />
      </div>
    );
  }
  return { Page, generateMetadata };
}
