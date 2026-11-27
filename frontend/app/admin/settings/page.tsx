import { AdminShell } from "@/components/admin-shell";
import { FormSwitch } from "@/components/form-switch";
import { Field, SelectField } from "@/components/form-fields";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { adminData } from "@/lib/inkwell";

export const metadata = { title: "站点设置 · Inkwell" };

type Settings = {
  title: string; site_url: string; description: string; keywords: string;
  avatar_url: string; home_quotes: string; icp_number: string; footer_text: string;
  page_size: number; timezone_offset: number; feed_size: number; feed_full_text: boolean;
  comments_enabled: boolean; comments_moderation: boolean; comments_require_email: boolean;
  comments_require_url: boolean; comments_close_days: number; permalink_style: string;
};

export default async function SettingsPage({ searchParams }: { searchParams: Promise<{ notice?: string }> }) {
  const { notice } = await searchParams;
  const path = "/admin/settings";
  const { settings: s, ...data } = await adminData<{ settings: Settings; notice: string | null }>(
    "settings" + (typeof notice === "string" ? "?notice=" + encodeURIComponent(notice) : ""), path,
  );
  return (
    <AdminShell site={data.site_title} user={data.user} csrf={data.csrf} sidebarOpen={data.sidebarOpen} title="站点设置">
      <form className="mx-auto w-full max-w-4xl space-y-5 px-4 py-6 sm:px-7" action={path} method="post">
        <input type="hidden" name="_csrf" value={data.csrf} />
        {data.notice && <p role="status">{data.notice}</p>}
        <FormCard title="基本信息">
          <div className="grid gap-4 sm:grid-cols-2">
            <Field label="站点标题" name="site_title" defaultValue={s.title} required />
            <Field label="站点地址" type="url" name="site_url" defaultValue={s.site_url} required />
          </div>
          <Field label="站点描述" name="site_description" defaultValue={s.description} multiline={3} />
          <Field label="关键词" name="site_keywords" defaultValue={s.keywords} />
          <Field label="站点头像" type="url" name="avatar_url" defaultValue={s.avatar_url} />
          <Field label="首页引语" name="home_quotes" defaultValue={s.home_quotes} multiline={6} hint="用空行分隔不同引语。" />
          <Field label="ICP备案号" name="icp_number" defaultValue={s.icp_number} />
          <Field label="页脚文字" name="footer_text" defaultValue={s.footer_text} />
        </FormCard>
        <FormCard title="阅读与时间">
          <div className="grid gap-4 sm:grid-cols-3">
            <Field label="每页文章数" type="number" name="page_size" defaultValue={s.page_size} min={1} max={100} required />
            <Field label="时区偏移（分钟）" type="number" name="timezone_offset" defaultValue={s.timezone_offset} min={-720} max={840} required />
            <Field label="RSS/Atom 条数" type="number" name="feed_size" defaultValue={s.feed_size} min={1} max={100} required />
          </div>
          <FormSwitch name="feed_full_text" enabled={s.feed_full_text}>RSS/Atom 输出全文</FormSwitch>
        </FormCard>
        <FormCard title="评论">
          <FormSwitch name="comments_enabled" enabled={s.comments_enabled}>启用评论</FormSwitch>
          <FormSwitch name="comments_moderation" enabled={s.comments_moderation}>新评论需要审核</FormSwitch>
          <FormSwitch name="comments_require_email" enabled={s.comments_require_email}>评论必须填写邮箱</FormSwitch>
          <FormSwitch name="comments_require_url" enabled={s.comments_require_url}>评论必须填写网址</FormSwitch>
          <Field label="文章发布后多少天关闭评论" type="number" name="comments_close_days" defaultValue={s.comments_close_days} min={0} max={3650} hint="填 0 表示一直开放。" required />
        </FormCard>
        <FormCard title="永久链接">
          <SelectField label="文章链接格式" name="permalink_style" defaultValue={s.permalink_style}>
            <option value="archives">/archives/文章缩略名</option>
            <option value="posts">/posts/文章缩略名</option>
          </SelectField>
        </FormCard>
        <Button type="submit">保存设置</Button>
      </form>
    </AdminShell>
  );
}

function FormCard({ title, children }: { title: string; children: React.ReactNode }) {
  return <Card><CardHeader><CardTitle>{title}</CardTitle></CardHeader><CardContent className="grid gap-4">{children}</CardContent></Card>;
}
