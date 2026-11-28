import type { Metadata } from "next";
import { Mermaid } from "@/components/mermaid";
import { ArticleToc } from "@/components/article-toc";
import { SiteFooter } from "@/components/site-footer";
import { SiteHeader } from "@/components/site-header";
import { Button } from "@/components/ui/button";
import { article } from "@/lib/inkwell";

type Props = {
  params: Promise<{ slug: string }>;
  searchParams: Promise<{ reply?: string; comment?: string }>;
};

export async function articleMetadata({ params }: Props, kind: "articles" | "pages"): Promise<Metadata> {
  const data = await article((await params).slug, kind);
  return {
    title: data.title + " · " + data.site_title,
    description: data.description,
    robots: data.is_public ? undefined : { index: false, follow: false },
    alternates: { canonical: data.canonical, types: { "application/rss+xml": "/feed.xml" } },
    openGraph: { title: data.title, description: data.description, url: data.canonical, type: "article" },
  };
}

export async function articlePage({ params, searchParams }: Props, kind: "articles" | "pages") {
  const data = await article((await params).slug, kind);
  const query = await searchParams;
  const reply = data.comments.find(({ id }) => String(id) === query.reply);
  const message = { ok: "评论已发表。", pending: "评论已提交，正在等待审核。", error: "评论提交失败，请检查填写内容。" };
  const notice = query.comment && message[query.comment as keyof typeof message];
  return (
    <>
      <SiteHeader title={data.site_title} avatar={data.avatar_url} />
      <main className={"mx-auto grid max-w-[84rem] gap-8 px-5 py-12 xl:grid-cols-[13rem_minmax(0,1fr)_11rem]" + (data.headings.length ? " lg:grid-cols-[11rem_minmax(0,1fr)]" : "")}>
        <ArticleToc headings={data.headings} />
        <article className="mx-auto w-full min-w-0 max-w-[50rem] xl:col-start-2">
          <header className="mb-10">
            {!data.is_public && <p className="mb-3 text-sm text-muted-foreground">仅后台人员可见的预览</p>}
            <h1 className="text-3xl font-semibold tracking-tight sm:text-4xl">{data.title}</h1>
            <div className="mt-4 flex flex-wrap gap-3 text-sm text-muted-foreground">
              <time>{data.published_label}</time>
              <span>{data.reading_minutes} 分钟阅读</span>
              {data.categories.map(({ id, name, slug }) => <a key={id} href={"/categories/" + encodeURIComponent(slug)}>{name}</a>)}
              {data.tags.map(({ id, name, slug }) => <a key={id} href={"/tags/" + encodeURIComponent(slug)}>#{name}</a>)}
            </div>
          </header>
          <div className="article-body reading-prose" dangerouslySetInnerHTML={{ __html: data.html }} />
          {data.has_mermaid && <Mermaid />}
          {data.is_post && <><nav aria-label="相邻文章" className="my-10 flex flex-wrap gap-2 border-y border-border py-4">
            {data.older && <Button variant="outline" asChild><a href={data.older.path}>上一篇 · {data.older.title}</a></Button>}
            {data.newer && <Button variant="outline" asChild><a href={data.newer.path}>下一篇 · {data.newer.title}</a></Button>}
          </nav>
          <section id="comments" className="scroll-mt-20">
            <h2 className="mb-4 text-xl font-semibold">评论</h2>
            {notice && <p role="status" className="mb-4 text-sm">{notice}</p>}
            <ol className="grid gap-4">
              {data.comments.map((item) => (
                <li key={item.id} id={"comment-" + item.id} className="scroll-mt-20 rounded-lg border border-border p-4"
                  style={{ marginInlineStart: Math.min(item.depth, 4) * 10 }}>
                  <strong>{item.author}</strong> <time className="text-xs text-muted-foreground">{item.date}</time>
                  <p className="my-2 whitespace-pre-wrap">{item.body}</p>
                  {data.allow_comments && <a className="text-sm underline" href={data.path + "?reply=" + item.id + "#comment-form"}>回复</a>}
                </li>
              ))}
            </ol>
            {data.allow_comments && (
              <form id="comment-form" method="post" action={"/comments/" + data.id} className="mt-6 grid gap-4 scroll-mt-20">
                <input type="hidden" name="parent_id" value={reply?.id ?? 0} />
                <input tabIndex={-1} autoComplete="off" name="website" className="sr-only" aria-hidden="true" />
                {reply && <p>回复 {reply.author} · <a href={data.path + "#comment-form"} className="underline">取消</a></p>}
                <label className="grid gap-1 text-sm">昵称<input className="rounded-md border border-input p-2" name="author" required /></label>
                <label className="grid gap-1 text-sm">邮箱<input className="rounded-md border border-input p-2" name="email" type="email" required={data.require_email} /></label>
                <label className="grid gap-1 text-sm">网址<input className="rounded-md border border-input p-2" name="url" type="url" required={data.require_url} /></label>
                <label className="grid gap-1 text-sm">评论<textarea className="rounded-md border border-input p-2" name="body" required /></label>
                <Button type="submit" className="justify-self-start">发表评论</Button>
              </form>
            )}
          </section></>}
        </article>
        <aside className="hidden text-sm text-muted-foreground xl:block">
          <a href="/" className="font-medium text-foreground">{data.site_title}</a>
          <p className="my-2">{data.site_description}</p>
          <a href="/feed.xml" className="underline">RSS</a>
        </aside>
      </main>
      <SiteFooter year={data.year} icp={data.icp_number} text={data.footer_text} />
    </>
  );
}
