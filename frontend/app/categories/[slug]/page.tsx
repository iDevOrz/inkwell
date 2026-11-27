import { listingRoute } from "@/components/listing-page";

const route = listingRoute(({ slug }: { slug: string }) => "categories/" + encodeURIComponent(slug));
export const generateMetadata = route.generateMetadata;
export default route.Page;
