import { headers } from "next/headers";
import { Field } from "@/components/form-fields";
import { ThemeToggle } from "@/components/theme";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";

export const metadata = { title: "登录 · Inkwell" };

export default async function Page() {
  const state = (await headers()).get("x-inkwell-login");
  if (!state) throw new Error("Missing login response");
  const login: { title: string; csrf: string; next: string; error: string | null } = JSON.parse(decodeURIComponent(state));
  return <main className="mx-auto grid min-h-screen w-full max-w-md place-content-center p-5">
    <Card className="w-full min-w-[min(20rem,80vw)]">
      <CardHeader className="flex items-center justify-between"><CardTitle>{login.title}</CardTitle><ThemeToggle /></CardHeader>
      <CardContent>
        <form method="post" action="/admin/login" className="grid gap-4">
          <input type="hidden" name="csrf" value={login.csrf} />
          <input type="hidden" name="next" value={login.next} />
          {login.error && <p role="alert" className="text-destructive">{login.error}</p>}
          <Field label="用户名" name="username" autoComplete="username" required />
          <Field label="密码" type="password" name="password" autoComplete="current-password" required />
          <Button type="submit">登录</Button>
          <Button variant="ghost" asChild><a href="/">← 返回首页</a></Button>
        </form>
      </CardContent>
    </Card>
  </main>;
}
