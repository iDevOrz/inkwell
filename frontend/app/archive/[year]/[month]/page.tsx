import { listingRoute } from "@/components/listing-page";

const route = listingRoute(({ year, month }: { year: string; month: string }) => "archive/" + encodeURIComponent(year) + "/" + encodeURIComponent(month));
export const generateMetadata = route.generateMetadata;
export default route.Page;
