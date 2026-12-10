import { HomePage, homeMetadata } from "@/components/home-page";

export const generateMetadata = () => homeMetadata();
export default function Page() {
  return <HomePage />;
}
