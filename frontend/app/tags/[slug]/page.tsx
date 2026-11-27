import { listingRoute } from "@/components/listing-page";

const route = listingRoute(({ slug }: { slug: string }) => "tags/" + encodeURIComponent(slug));
export const generateMetadata = route.generateMetadata;
export default route.Page;
