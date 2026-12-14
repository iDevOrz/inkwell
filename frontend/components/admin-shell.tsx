"use client";

import { usePathname } from "next/navigation";
import { Activity, BarChart3, BookOpen, ClipboardList, FileText, Home, Image, LayoutDashboard, MessageSquare, Notebook, Settings, Users, Archive, Tag, KeyRound, LogOut } from "lucide-react";
import { ThemeToggle } from "@/components/theme";
import { Sidebar, SidebarContent, SidebarFooter, SidebarHeader, SidebarInset, SidebarMenu, SidebarMenuButton, SidebarMenuItem, SidebarProvider, SidebarTrigger } from "@/components/ui/sidebar";

const items = [
  ["/admin", "仪表盘", LayoutDashboard],
  ["/admin/analytics", "访问统计", BarChart3],
  ["/admin/posts", "文章", BookOpen],
  ["/admin/pages", "页面", FileText],
  ["/admin/notes", "笔记", Notebook],
  ["/admin/review", "内容审阅", ClipboardList],
  ["/admin/terms", "标签", Tag],
  ["/admin/comments", "评论", MessageSquare],
  ["/admin/media", "媒体", Image],
] as const;

export function AdminShell({ site, user, sidebarOpen, csrf, title, actions, children }: {
  site: string;
  user: { display_name: string; role: string };
  sidebarOpen: boolean;
  csrf: string;
  title: string;
  actions?: React.ReactNode;
  children: React.ReactNode;
}) {
  const path = usePathname();
  const activePath = path.endsWith("/annotate") ? "/admin/review" : path;
  const links = user.role === "admin" ? [...items, ["/admin/traffic", "全站流量", Activity] as const, ["/admin/users", "用户", Users] as const, ["/admin/settings", "设置", Settings] as const, ["/admin/backup", "备份与恢复", Archive] as const, ["/admin/tokens", "MCP Token", KeyRound] as const] : items;
  return (
    <SidebarProvider defaultOpen={sidebarOpen}>
      <Sidebar collapsible="icon">
        <SidebarHeader>
          <SidebarMenu>
            <SidebarMenuItem>
              <SidebarMenuButton tooltip={site} asChild>
                <a href="/"><Home /> <span>{site}</span></a>
              </SidebarMenuButton>
            </SidebarMenuItem>
          </SidebarMenu>
        </SidebarHeader>
        <SidebarContent>
          <SidebarMenu className="px-2">
            {links.map(([href, label, Icon]) => (
              <SidebarMenuItem key={href}>
                <SidebarMenuButton tooltip={label} isActive={activePath === href} asChild>
                  <a href={href} aria-current={activePath === href ? "page" : undefined}><Icon /><span>{label}</span></a>
                </SidebarMenuButton>
              </SidebarMenuItem>
            ))}
          </SidebarMenu>
        </SidebarContent>
        <SidebarFooter>
          <SidebarMenu>
            <SidebarMenuItem>
              <SidebarMenuButton tooltip="个人设置" asChild><a href="/admin/profile"><Users /><span>{user.display_name}</span></a></SidebarMenuButton>
            </SidebarMenuItem>
          </SidebarMenu>
          <form method="post" action="/admin/logout">
            <input type="hidden" name="_csrf" value={csrf} />
            <SidebarMenuButton type="submit" tooltip="退出登录"><LogOut /><span>退出登录</span></SidebarMenuButton>
          </form>
        </SidebarFooter>
      </Sidebar>
      <SidebarInset>
        <header className="flex min-w-0 items-center gap-2 border-b border-border px-3 py-2 sm:gap-3 sm:px-5">
          <SidebarTrigger aria-label="切换侧栏" className="size-11 shrink-0 lg:size-8" />
          <span className="min-w-0 flex-1 truncate text-sm font-medium">{title}</span>
          {actions}
          <ThemeToggle />
        </header>
        {children}
      </SidebarInset>
    </SidebarProvider>
  );
}
