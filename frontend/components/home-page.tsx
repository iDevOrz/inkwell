import type { Metadata } from "next";
import { SiteHeader } from "@/components/site-header";
import { SiteFooter } from "@/components/site-footer";
import { Timeline } from "@/components/timeline";
import { timeline } from "@/lib/inkwell";

export async function homeMetadata(all = false): Promise<Metadata> {
  const site = await timeline("", all);
  return {
    title: site.title,
    description: site.description,
    alternates: { canonical: site.canonical, types: { "application/rss+xml": "/feed.xml", "application/atom+xml": "/atom.xml" } },
    openGraph: { title: site.title, description: site.description, url: site.canonical, type: "website" },
  };
}

export async function HomePage({ all = false }: { all?: boolean }) {
  const site = await timeline("", all);
  return (
    <div className="flex min-h-screen flex-col">
      <SiteHeader title={site.title} avatar={site.avatar_url} home />
      <main className="mx-auto w-full max-w-4xl flex-1 px-5 pb-16">
        {(site.quote || site.description) && <section className="my-12 max-w-2xl text-muted-foreground">
          <p className="whitespace-pre-line text-lg leading-relaxed">{site.quote ?? site.description}</p>
        </section>}
        <section aria-labelledby="writing-heading" className="pt-8">
          <header className="mb-8 flex items-baseline justify-between">
            <h1 id="writing-heading" className="text-2xl font-semibold tracking-tight">Writing</h1>
            <span className="text-sm text-muted-foreground">{site.total} 篇</span>
          </header>
          <Timeline initial={site.timeline} cursor={site.more} showFullTimeline={!all} />
        </section>
      </main>
      <SiteFooter year={site.year} icp={site.icp_number} text={site.footer_text} />
    </div>
  );
}
