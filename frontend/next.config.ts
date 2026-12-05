import type { NextConfig } from "next"

/**
 * Backend paths (/graphql, /t, /o, /w, /webhooks, /uploads, /files, /v1/mcp,
 * POST /unsubscribe/…) are proxied in `src/proxy.ts`, which reads
 * BACKEND_URL per request. `rewrites()` would be frozen into the routes
 * manifest at build time, so none are defined here.
 */
const nextConfig: NextConfig = {
  output: "standalone",
  poweredByHeader: false,
  turbopack: {
    rules: {
      "*.css": {
        loaders: ["@tailwindcss/turbopack"],
        as: "*.css",
      },
    },
  },
}

export default nextConfig
