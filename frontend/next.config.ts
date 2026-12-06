import type { NextConfig } from "next"

/**
 * Backend paths (/graphql, /t, /o, /w, /webhooks, /uploads, /files, /v1/mcp,
 * POST /unsubscribe/…) are proxied in `src/proxy.ts`, which reads
 * BACKEND_URL per request. `rewrites()` would be frozen into the routes
 * manifest at build time, so none are defined here.
 */
/** Public pages that list owners embed in their own sites (iframe forms). */
const EMBEDDABLE = ["subscribe", "confirm", "unsubscribe", "subscription", "delete-data", "data-deletion"]
/** Backend responses proxied by src/proxy.ts keep the backend's own headers. */
const BACKEND = ["graphql", "t", "o", "w", "webhooks", "uploads", "files", "v1", "healthz", "forms"]

const baseHeaders = [
  { key: "Referrer-Policy", value: "strict-origin-when-cross-origin" },
  { key: "X-Content-Type-Options", value: "nosniff" },
  {
    key: "Permissions-Policy",
    value: "camera=(), microphone=(), geolocation=(), payment=(), usb=(), browsing-topics=()",
  },
]

const nextConfig: NextConfig = {
  output: "standalone",
  poweredByHeader: false,
  async headers() {
    const skip = [...EMBEDDABLE, ...BACKEND].join("|")
    return [
      {
        // App routes: never framed (clickjacking). No script CSP: Templatical and the
        // captcha widgets load code we don't want to break.
        source: `/((?!_next/|(?:${skip})(?:/|$)).*)`,
        headers: [
          ...baseHeaders,
          { key: "Content-Security-Policy", value: "frame-ancestors 'none'" },
          { key: "X-Frame-Options", value: "DENY" },
        ],
      },
      {
        // Public subscription pages may be embedded anywhere.
        source: `/:page(${EMBEDDABLE.join("|")})/:path*`,
        headers: [...baseHeaders, { key: "Content-Security-Policy", value: "frame-ancestors *" }],
      },
      {
        source: `/:page(${EMBEDDABLE.join("|")})`,
        headers: [...baseHeaders, { key: "Content-Security-Policy", value: "frame-ancestors *" }],
      },
    ]
  },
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
