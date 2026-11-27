import { AdminPage, resource, type Search } from "@/components/admin-page";
import { ConfirmForm } from "@/components/confirm-form";
import { Field, SelectField } from "@/components/form-fields";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";

export const metadata = { title: "Review · Inkwell" };
type Review = {
  reviews: { id: number; title: string; url: string; kind: string; date: string; excerpt: string }[];
  comments: { id: number; author: string; body: string; content_title: string; content_admin_url: string }[];
};

export default async function Page({ searchParams }: { searchParams: Search }) {
  const context = await resource<Review>("review", searchParams);
  return <AdminPage context={context} title="Review">
    <section className="grid gap-4"><h2 className="text-xl font-semibold">待审阅的内容</h2>
      {!context.data.reviews.length && <p className="text-muted-foreground">没有待 Review 的内容。</p>}
      {context.data.reviews.map((review) => <Card key={review.id}>
        <CardHeader><CardTitle><a href={review.url} className="hover:underline">{review.title}</a></CardTitle></CardHeader>
        <CardContent className="grid gap-3">
          <p className="text-sm text-muted-foreground">{review.date} · {review.excerpt}</p>
          <form method="post" action={"/admin/review/" + review.id} className="grid gap-3">
            <input type="hidden" name="_csrf" value={context.csrf} />
            <SelectField label="审阅结论" name="verdict"><option value="approved">通过</option><option value="changes_requested">请求修改</option></SelectField>
            {review.kind !== "note" && <label className="flex items-center gap-2 text-sm"><input name="publish" value="1" type="checkbox" />通过后直接发布</label>}
            <Field label="审阅意见" name="notes" multiline={3} />
            <Button type="submit" className="justify-self-start">保存结论</Button>
          </form>
        </CardContent>
      </Card>)}
    </section>
    <section className="grid gap-4"><h2 className="text-xl font-semibold">待审核评论</h2>
      {!context.data.comments.length && <p className="text-muted-foreground">没有待审核评论。</p>}
      {context.data.comments.map((item) => <Card key={item.id}>
        <CardContent className="grid gap-3">
          <p><strong>{item.author}</strong> · <a href={item.content_admin_url} className="underline">{item.content_title}</a></p>
          <p className="whitespace-pre-wrap">{item.body}</p>
          <div className="flex gap-2">
            <ConfirmForm path={"/admin/comments/" + item.id + "/status"} csrf={context.csrf} label="通过" fields={{ action: "approve" }} />
            <ConfirmForm path={"/admin/comments/" + item.id + "/status"} csrf={context.csrf} label="标为垃圾" fields={{ action: "spam" }} />
          </div>
        </CardContent>
      </Card>)}
    </section>
  </AdminPage>;
}
