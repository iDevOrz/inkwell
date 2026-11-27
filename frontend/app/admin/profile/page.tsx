import { AdminPage, resource, type Search } from "@/components/admin-page";
import { Field } from "@/components/form-fields";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";

export const metadata = { title: "个人设置 · Inkwell" };

export default async function Page({ searchParams }: { searchParams: Search }) {
  const context = await resource<{ display_name: string; email: string | null; homepage: string | null }>("profile", searchParams);
  return <AdminPage context={context} title="个人设置">
    <Card>
      <CardHeader><CardTitle>个人资料</CardTitle></CardHeader>
      <CardContent>
        <form method="post" action="/admin/profile" className="grid max-w-xl gap-4">
          <input type="hidden" name="_csrf" value={context.csrf} />
          <Field label="昵称" name="display_name" defaultValue={context.data.display_name} required maxLength={128} />
          <Field label="邮箱" name="email" type="email" defaultValue={context.data.email ?? ""} maxLength={254} />
          <Field label="个人主页" name="homepage" type="url" defaultValue={context.data.homepage ?? ""} />
          <div className="flex gap-2"><Button type="submit">保存资料</Button><Button variant="outline" asChild><a href="/admin/password">修改密码</a></Button></div>
        </form>
      </CardContent>
    </Card>
  </AdminPage>;
}
