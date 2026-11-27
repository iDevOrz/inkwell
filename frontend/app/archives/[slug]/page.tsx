import { articleMetadata, articlePage } from "@/components/article-page";

type Props = Parameters<typeof articlePage>[0];
export const generateMetadata = (props: Props) => articleMetadata(props, "articles");
export default function Page(props: Props) {
  return articlePage(props, "articles");
}
