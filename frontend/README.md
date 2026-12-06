# Mailer frontend

Next.js 16 (App Router, Turbopack) + shadcn/ui (Base UI, nova) + Templatical.
Talks to the Rust backend through a generated, typed GraphQL SDK.

```bash
bun install
bun run codegen   # introspects the running backend ($BACKEND_URL/graphql) + src/graphql/**/*.graphql → src/gql/sdk.ts
bun dev           # http://localhost:3000, proxies /graphql etc. to BACKEND_URL
```

- `BACKEND_URL` (default `http://localhost:8080`) — Rust backend, used at runtime by
  `src/proxy.ts` (per request) and by the
  server SDK.
- `APP_URL` (**required in production**) — the public origin (e.g.
  `https://mail.example.com`), sent as `Origin` on server-side GraphQL calls
  so the backend CSRF check passes. Server rendering fails fast without it;
  in development it falls back to the request host. Client IP headers are not
  forwarded to the backend.

Checks: `bun run codegen && bun run lint && bunx tsc --noEmit && bun run build`.
REST file endpoints (CSV exports, previews) are listed in `API_FILES.md`.

- `NEXT_PUBLIC_GRAPHQL_WS_URL` (dev only, ignored in production builds) —
  WebSocket URL for live `campaignProgress` under `bun dev`
  (e.g. `ws://localhost:8080/graphql/ws`). Production always uses same-origin
  `/graphql/ws`: in Kubernetes the Gateway routes it to the backend. The Next
  proxy can't upgrade WebSockets, so under docker-compose (no Gateway) the
  socket fails and the campaign progress card falls back to polling every 5s.
