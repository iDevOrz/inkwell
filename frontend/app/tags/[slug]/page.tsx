import { listingRoute } from "@/components/listing-page";

const route = listingRoute(({ slug }: { slug: string }) => {
  // Direct requests can pass an already encoded slug to this route.
  try {
    slug = decodeURIComponent(slug);
  } catch {
    // Leave malformed escapes for the backend to treat as an unknown tag.
  }
  return "tags/" + encodeURIComponent(slug);
});
export const generateMetadata = route.generateMetadata;
export default route.Page;
