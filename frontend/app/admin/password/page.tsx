import { AdminPage, resource, type Search } from "@/components/admin-page";
import { Field } from "@/components/form-fields";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";

export const metadata = { title: "修改密码 · Inkwell" };

export default async function Page({ searchParams }: { searchParams: Search }) {
  const context = await resource<null>("password", searchParams);
  return <AdminPage context={context} title="修改密码">
    <Card>
      <CardHeader><CardTitle>更新登录密码</CardTitle></CardHeader>
      <CardContent>
        <form method="post" action="/admin/password" className="grid max-w-xl gap-4">
          <input type="hidden" name="_csrf" value={context.csrf} />
          <Field label="原密码" name="old_password" type="password" autoComplete="current-password" required />
          <Field label="新密码" name="new_password" type="password" autoComplete="new-password" minLength={8} required />
          <Field label="确认新密码" name="confirm_password" type="password" autoComplete="new-password" minLength={8} required />
          <Button type="submit" className="justify-self-start">修改密码</Button>
        </form>
      </CardContent>
    </Card>
  </AdminPage>;
}
