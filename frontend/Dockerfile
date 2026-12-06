# syntax=docker/dockerfile:1

# ── deps ─────────────────────────────────────────────────────────────────────
FROM oven/bun:1-alpine AS deps
WORKDIR /app
COPY package.json bun.lock ./
RUN bun install --frozen-lockfile

# ── build ────────────────────────────────────────────────────────────────────
FROM oven/bun:1-alpine AS build
WORKDIR /app
ENV NEXT_TELEMETRY_DISABLED=1
COPY --from=deps /app/node_modules ./node_modules
COPY . .
RUN bun run build

# ── runner ───────────────────────────────────────────────────────────────────
FROM oven/bun:1-alpine AS runner
WORKDIR /app
ENV NODE_ENV=production \
    NEXT_TELEMETRY_DISABLED=1 \
    HOSTNAME=0.0.0.0 \
    PORT=3000
# BACKEND_URL is read at runtime by src/proxy.ts and the server SDK
# (e.g. http://127.0.0.1:8080 in the shared Pod); APP_URL (the public
# origin) is required at runtime. Nothing is baked in. The campaign progress
# WebSocket always uses same-origin /graphql/ws (routed by the Gateway in
# Kubernetes); NEXT_PUBLIC_GRAPHQL_WS_URL is a dev-only override.

RUN addgroup -S -g 10001 app && adduser -S -u 10001 -G app app

COPY --from=build --chown=10001:10001 /app/public ./public
COPY --from=build --chown=10001:10001 /app/.next/standalone ./
COPY --from=build --chown=10001:10001 /app/.next/static ./.next/static

USER 10001:10001
EXPOSE 3000
CMD ["bun", "server.js"]
