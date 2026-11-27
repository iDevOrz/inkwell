import { Button } from "@/components/ui/button";

export default function NotFound() {
  return (
    <main className="mx-auto max-w-xl px-5 py-20">
      <h1 className="mb-4 text-3xl font-semibold">找不到页面</h1>
      <Button asChild><a href="/">返回首页</a></Button>
    </main>
  );
}
