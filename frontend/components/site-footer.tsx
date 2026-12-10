export function SiteFooter({ year, icp, text }: { year: string; icp: string; text: string }) {
  const links = [["/feed.xml", "RSS"], ["/atom.xml", "Atom"], ["/sitemap.xml", "Sitemap"]];
  return <footer className="border-t border-border">
    <div className="mx-auto flex max-w-6xl flex-wrap justify-between gap-3 px-5 py-5 text-sm text-muted-foreground">
      <div>© {year} · <a href="https://github.com/iDevOrz/inkwell" className="hover:underline">Inkwell</a>
        {icp && <> · <a href="https://beian.miit.gov.cn/" rel="noopener" className="hover:underline">{icp}</a></>}
        {text.trim() && !["由 typecho-rs 驱动", "由 inkwell 驱动"].includes(text) && <p>{text}</p>}
      </div>
      <nav aria-label="订阅" className="flex gap-4">
        {links.map(([href, label]) => <a key={href} href={href} className="hover:underline">{label}</a>)}
      </nav>
    </div>
  </footer>;
}
