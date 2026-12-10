import { AdminShell } from "@/components/admin-shell";
import { ConfirmForm } from "@/components/confirm-form";
import { Field, SelectField } from "@/components/form-fields";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { adminData } from "@/lib/inkwell";

export const metadata = { title: "用户管理 · Inkwell" };

type User = { id: number; username: string; display_name: string; email: string | null; role: string };
type Role = [string, string];

export default async function UsersPage({ searchParams }: { searchParams: Promise<{ notice?: string }> }) {
  const { notice } = await searchParams;
  const data = await adminData<{ users: User[]; roles: Role[]; notice: string | null }>(
    "users" + (typeof notice === "string" ? "?notice=" + encodeURIComponent(notice) : ""), "/admin/users",
  );
  return (
    <AdminShell site={data.site_title} user={data.user} csrf={data.csrf} sidebarOpen={data.sidebarOpen} title="用户管理">
      <div className="mx-auto w-full max-w-5xl space-y-5 px-4 py-6 sm:px-7">
        {data.notice && <p role="status">{data.notice}</p>}
        <UserCard roles={data.roles} csrf={data.csrf} currentUser={data.user.id} />
        {data.users.map((user) => <UserCard key={user.id} roles={data.roles} csrf={data.csrf} user={user} currentUser={data.user.id} />)}
      </div>
    </AdminShell>
  );
}

function UserCard({ roles, csrf, user, currentUser }: { roles: Role[]; csrf: string; user?: User; currentUser: number }) {
  const path = "/admin/users" + (user ? "/" + user.id : "");
  const own = user?.id === currentUser;
  return (
    <Card>
      <CardHeader><CardTitle>{user?.username ?? "添加用户"}</CardTitle></CardHeader>
      <CardContent className="grid gap-4">
        <form method="post" action={path} className="grid gap-4">
          <input type="hidden" name="_csrf" value={csrf} />
          <div className="grid gap-4 sm:grid-cols-2">
            {!user && <Field label="用户名" name="username" required maxLength={128} autoComplete="off" />}
            <Field label="昵称" name="display_name" defaultValue={user?.display_name} required maxLength={128} />
            <Field label="电子邮箱" name="email" type="email" defaultValue={user?.email ?? ""} maxLength={254} />
            {own ? <>
              <input name="role" type="hidden" value="admin" />
              <input name="password" type="hidden" value="" />
            </> : <>
              <SelectField label="角色" name="role" defaultValue={user?.role ?? "subscriber"}>
                {roles.map(([value, label]) => <option value={value} key={value}>{label}</option>)}
              </SelectField>
              <Field label={user ? "新密码" : "初始密码"} name="password" type="password" placeholder={user ? "留空则保留" : undefined} required={!user} minLength={8} autoComplete="new-password" />
            </>}
          </div>
          <Button type="submit" className="justify-self-start">{user ? "保存" : "添加用户"}</Button>
        </form>
        {user && <div className="flex flex-wrap gap-2">
          <ConfirmForm path={path + "/revoke"} csrf={csrf} label="撤销登录" message="撤销该用户的所有登录会话？" />
          {!own && <ConfirmForm path={path + "/delete"} csrf={csrf} label="删除用户" message="删除该用户？其内容会转给当前管理员。" />}
        </div>}
      </CardContent>
    </Card>
  );
}
