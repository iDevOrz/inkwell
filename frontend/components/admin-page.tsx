import { AdminShell } from "@/components/admin-shell";
import { adminData, type AdminContext } from "@/lib/inkwell";

export type Search = Promise<Record<string, string | undefined>>;

export async function resource<T>(name: string, searchParams?: Search, returnPath?: string) {
  const params = await searchParams;
  const query = new URLSearchParams();
  for (const key of ["notice", "error", "status", "page", "edit"]) {
    const value = params?.[key];
    if (typeof value === "string") query.set(key, value);
  }
  const suffix = query.size ? "?" + query : "";
  const destination = returnPath ?? "/admin/" + name.replace(/^content\//, "");
  const returnQuery = query.size ? (destination.includes("?") ? "&" : "?") + query : "";
  return adminData<{ data: T; notice: string | null; error: string | null }>(
    name + suffix, destination + returnQuery,
  );
}

export function AdminPage({ context, title, children, fullWidth, actions }: {
  context: AdminContext & { notice?: string | null; error?: string | null };
  title: string;
  children: React.ReactNode;
  fullWidth?: boolean;
  actions?: React.ReactNode;
}) {
  return <AdminShell site={context.site_title} user={context.user} csrf={context.csrf} sidebarOpen={context.sidebarOpen} title={title} actions={actions}>
    <div className={`mx-auto w-full min-w-0 space-y-5 px-4 py-6 sm:px-7 ${fullWidth ? "" : "max-w-6xl"}`}>
      {context.notice && <p role="status">{context.notice}</p>}
      {context.error && <p role="alert" className="text-destructive">{context.error}</p>}
      {children}
    </div>
  </AdminShell>;
}
