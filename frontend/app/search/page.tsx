import { listingRoute } from "@/components/listing-page";

const route = listingRoute(() => "search", true);
export const generateMetadata = route.generateMetadata;
export default route.Page;
