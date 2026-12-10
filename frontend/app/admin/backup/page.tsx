import { AdminPage, resource } from "@/components/admin-page";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";

export const metadata = { title: "备份与恢复 · Inkwell" };

export default async function Page() {
  const context = await resource<null>("backup");
  return <AdminPage context={context} title="备份与恢复">
    <Card>
      <CardHeader><CardTitle>整站备份</CardTitle></CardHeader>
      <CardContent className="grid gap-3">
        <p>停止 Inkwell 和其他写入进程，用同一套环境配置运行：</p>
        <pre className="overflow-x-auto rounded-md bg-muted p-3">inkwell backup /path/to/new-backup</pre>
        <p>备份含 SQLite 和上传附件，请保存到只有管理员可读的位置。</p>
      </CardContent>
    </Card>
    <Card>
      <CardHeader><CardTitle>恢复与验证</CardTitle></CardHeader>
      <CardContent className="grid gap-3">
        <p>恢复命令检查数据库和附件，并输出到新目录。</p>
        <pre className="overflow-x-auto rounded-md bg-muted p-3">inkwell restore /path/to/backup /path/to/new-data</pre>
        <p>用独立端口和恢复目录启动 Inkwell，核对内容后再切换正式环境。若配置了 DATABASE_URL，请将它指向恢复目录中的 inkwell.db。</p>
      </CardContent>
    </Card>
  </AdminPage>;
}
