const rust = process.env.INKWELL_API_ORIGIN ?? "http://127.0.0.1:38082";

const rustRoutes = [
  "/api/:path*",
  "/comments/:path*",
  "/categories/:path*",
  "/media/:path*",
  "/static/:path*",
  "/timeline/more",
  "/feed.xml",
  "/atom.xml",
  "/sitemap.xml",
  "/robots.txt",
  "/mcp",
  "/healthz",
];

/** @type {import("next").NextConfig} */
const config = {
  devIndicators: false,
  poweredByHeader: false,
  // Preserve multipart requests up to the Rust API's 50 MiB cap.
  experimental: { proxyClientMaxBodySize: 50 * 1024 * 1024 },
  async rewrites() {
    return rustRoutes.map((source) => ({ source, destination: rust + source }));
  },
  async headers() {
    return [{
      source: "/:path*",
      headers: [
        { key: "X-Content-Type-Options", value: "nosniff" },
        { key: "X-Frame-Options", value: "DENY" },
        { key: "Referrer-Policy", value: "strict-origin-when-cross-origin" },
        { key: "Permissions-Policy", value: "camera=(), microphone=(), geolocation=()" },
        {
          key: "Content-Security-Policy",
          value: "default-src 'self'; img-src 'self' data: https:; style-src 'self' 'unsafe-inline'; script-src 'self' 'unsafe-inline'; frame-ancestors 'none'; base-uri 'self'; form-action 'self'",
        },
      ],
    }];
  },
};

export default config;
