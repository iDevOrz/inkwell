import { HomePage, homeMetadata } from "@/components/home-page";

export const generateMetadata = () => homeMetadata(true);
export default function Page() {
  return <HomePage all />;
}
