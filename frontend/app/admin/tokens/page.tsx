import { AdminPage, resource, type Search } from "@/components/admin-page";
import { ConfirmForm } from "@/components/confirm-form";
import { TokenCreate } from "@/components/token-create";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";

export const metadata = { title: "MCP Token · Inkwell" };
type Tokens = {
  tokens: { id: number; name: string; scopes: string; created_label: string; last_used_label: string; revoked: boolean }[];
  scopes: { value: string; label: string; checked: boolean }[];
};

export default async function Page({ searchParams }: { searchParams: Search }) {
  const context = await resource<Tokens>("tokens", searchParams);
  return <AdminPage context={context} title="MCP Token">
    <Card>
      <CardHeader><CardTitle>在 Agent 中连接 Inkwell</CardTitle></CardHeader>
      <CardContent className="grid gap-2 text-sm">
        <p>在 Agent 中添加本站的 <code>/mcp</code> 地址，使用下方创建的 MCP Token 授权。</p>
        <p>给审阅或笔记 Agent 选择读取和写入权限。在内容审阅页可以复制一份审阅任务。</p>
        <p>想随手保存 Vibe Coding 上下文时，可以让 Agent 调用 <code>note_create</code>，用标题、Markdown 正文和可选标签写入私人笔记收件箱。使用公司账号时，请只保存允许带出公司的内容。</p>
      </CardContent>
    </Card>
    <Card>
      <CardHeader><CardTitle>创建 Token</CardTitle></CardHeader>
      <CardContent><TokenCreate scopes={context.data.scopes} csrf={context.csrf} /></CardContent>
    </Card>
    <Card>
      <CardHeader><CardTitle>已有 Token</CardTitle></CardHeader>
      <CardContent><ul className="divide-y divide-border">
        {context.data.tokens.map((item) => <li key={item.id} className="flex flex-wrap items-center justify-between gap-2 py-3">
          <div>
            <p className="font-medium">{item.name}</p>
            <p className="text-sm text-muted-foreground">{item.scopes} · 创建于 {item.created_label} · 最近使用 {item.last_used_label}</p>
          </div>
          {item.revoked ? <span className="text-sm text-muted-foreground">已撤销</span> :
            <ConfirmForm csrf={context.csrf} path={"/admin/tokens/" + item.id + "/revoke"} label="撤销" message="撤销后，该 Token 将立即失效。" />}
        </li>)}
      </ul></CardContent>
    </Card>
  </AdminPage>;
}
