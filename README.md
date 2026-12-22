# Mailer

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

Self-hosted email marketing: brands, lists, subscribers, segments, campaigns,
autoresponders, automation rules and deliverability, with a drag-and-drop
email editor, Liquid personalization, deep campaign analytics, a GraphQL API
and a Model Context Protocol (MCP) server for AI agents.

```
┌──────────────────────────┐   /graphql, /v1/mcp, /t /o /w, /webhooks,    ┌──────────────────────────┐
│ frontend/  Next.js 16    │   /uploads, /files, /forms  ───────────────▶ │ backend/  Rust           │
│ shadcn/ui · Templatical  │                                              │ Poem · async-graphql 8   │
│ generated GraphQL SDK    │ ◀─────────── GraphQL (typed SDK) ─────────── │ SeaORM 2 · rmcp (MCP)    │
└──────────────────────────┘                                              └────────────┬─────────────┘
                                                                                       │
                                                                              PostgreSQL 14+
```

---

## Features

- **Email editor:** [Templatical](https://templatical.com) with Liquid merge
  tags, logic tags, per-segment and per-field display conditions, real-subscriber
  previews, test sends, a media library and version history. MJML compiles on
  the server (`mrml`), and plain-text parts are generated with `html2text` or
  written by hand.
- **Personalization:** [Liquid](https://shopify.github.io/liquid/), e.g.
  `{{ subscriber.name | default: "there" }}`, `{{ links.unsubscribe }}`,
  `{% if subscriber.segments contains "…" %}`. The legacy `[Name]`-style tags
  still render. Templates are validated on save.
- **Inline images:** in a list's confirmation, thank-you and goodbye emails,
  `<img data-embed src="…/uploads/media/<file>">` carries that media-library
  image inside the message (`multipart/related`, `cid:`), so it shows without
  the reader loading remote images. Only the brand's own files are embedded,
  up to 5 images and 10 MB per email; anything else stays linked.
- **Sending:** per brand, through SMTP or the **Amazon SES API** (SESv2), with
  message tags. One click sets up the SES configuration set, SNS topic and
  subscription. Delivery, bounce, complaint and reject events are attributed
  per campaign.
- **Analytics:** human-only opens and clicks (bots, link scanners and Apple
  Mail Privacy Protection are filtered out), delivery, bounce and complaint
  rates, a campaign health score, top links with clickers, devices and
  clients, and countries, regions and cities. Opener and clicker lists are
  paginated.
- **Audience:** lists with custom fields, CSV import with progress, segments,
  housekeeping, double opt-in, a preference center, GDPR data deletion, and
  embeddable signup forms with a honeypot, **Cloudflare Turnstile** or
  **Google reCAPTCHA**.
- **Forms:** typed forms (text, email, phone, number, URL, date, checkbox,
  dropdown, radio and checkboxes, with hints and options) that your own server
  submits through the API. Every submission is stored with its consent and
  source. A form can subscribe the person to a list (always, only with
  marketing consent, or never) and copy fields into the list's custom fields.
  Submissions can be searched and exported as CSV.
- **Automation:** autoresponders (on signup or on a date field) and rules
  (notify by email or webhook on subscriber, campaign and form events).
- **Access control:**
  - **Owners** have full access.
  - **Team members** get access to one or more brands and granular
    read/write scopes per area (including a separate `campaigns:send`).
  - **API keys** are named, stored hashed, can be limited to brands and
    scopes, can expire, and are revocable.
  - Server-side sessions, TOTP 2FA and CSRF protection.
- **APIs:** the GraphQL API (`/graphql`, Relay connections, typed opaque
  ids) and an MCP server (`/v1/mcp`) with about 80 annotated tools.

---

## Repository layout

| Path | What |
|------|------|
| `backend/` | Rust crate: GraphQL API, MCP, tracking, webhooks, scheduler, migrations |
| `frontend/` | Next.js app (bun): shadcn/ui components, generated GraphQL SDK (`src/gql/sdk.ts`) |
| `helm/mailer/` | Helm chart: one Pod running both containers, exposed with the Gateway API |
| `docker-compose.yml` | Local stack: Postgres, Mailpit, backend, frontend |

---

## Quick start (Docker Compose)

```bash
docker compose up -d --build
```

- App: <http://localhost:3000>. Sign in with `admin@mailer.local` /
  `ChangeMe!2026` (`MAILER_ADMIN_EMAIL` / `MAILER_ADMIN_PASSWORD`).
- Mailpit (catches all mail): <http://localhost:8025>
- A fresh install has no brands. To catch a brand's mail in Mailpit, set its
  SMTP host to `mailpit` and port to `1025`.

The frontend proxies the backend paths, so only port 3000 is published.

---

## Development

Prerequisites: Rust 1.89+, [bun](https://bun.sh), PostgreSQL 14+ (or Docker).

```bash
cp .env.example backend/.env           # adjust DATABASE_URL etc.
make backend                           # cargo run (migrations run on start) → :8080
make frontend                          # bun dev → :3000 (BACKEND_URL=http://localhost:8080)
make codegen                           # regenerate frontend/src/gql/sdk.ts from live introspection
make check                             # fmt + clippy + tests, lint + typecheck
```

- **GraphQL schema:** the frontend SDK is generated from the **running
  backend's introspection**. Operations live in `frontend/src/graphql/**/*.graphql`;
  CI fails if the committed SDK drifts from the live schema.
- **GraphiQL:** available at `GET /graphql` when `APP_ENV=dev`.
- **Database tests:** set `MAILER_TEST_DATABASE_URL` /
  `MAILER_TEST_EMPTY_DATABASE_URL` to also run the tests that need Postgres.
- **Conventions:**
  - no raw SQL; use SeaORM / sea-query builders (CI greps for it)
  - every collection is a Relay connection
  - every operation runs through the authorized service layer with the
    caller's `Actor`

---

## Configuration

See [`.env.example`](.env.example) for every variable. The essentials:

| Variable | Purpose |
|----------|---------|
| `DATABASE_URL` | PostgreSQL connection string |
| `SECRET_KEY` | ≥ 32 chars. Encrypts opaque ids and signs tokens. Changing it invalidates existing links. Unless `APP_ENV=dev`, the backend refuses to start when it is missing, too short or an example value. |
| `APP_URL` | Public origin, used for links in emails and the CSRF/Origin check |
| `FRONTEND_URL` | Extra allowed browser origin (optional) |
| `UPLOADS_DIR` | Logos, media and attachments (`/app/uploads` in Docker) |
| `WEBHOOK_SECRET` | Shared secret for the SendGrid, Mailjet and Elastic Email webhooks (`?token=…`, `X-Webhook-Token` header or HTTP Basic password). Without it those endpoints are disabled (404). |
| `MAILER_ADMIN_EMAIL` / `MAILER_ADMIN_PASSWORD` | The account owner created on first start. Unless `APP_ENV=dev`, a missing or example password is replaced with a random one, logged once at startup. |
| `APP_ENV=dev` | Local development: enables GraphiQL and allows the example `SECRET_KEY` and admin password |
| `BACKEND_URL` (frontend) | Where the Next.js proxy forwards backend paths. Read at runtime. |

**Spam protection:** each brand chooses **None**, **Google reCAPTCHA v2** or
**Cloudflare Turnstile** under *Settings → Spam protection*. Tokens are
verified server-side for the hosted form and for embedded HTML forms.

**SES:** store the SES credentials under *Account*, choose *Amazon SES API* as
the brand's sending method, then *Set up SES events*. SNS posts to
`{APP_URL}/webhooks/sns/events`, and every message's signature is verified.
The SNS webhooks only accept (and only confirm subscriptions for) topics they
know: the topic created by a brand's SES event setup, or one listed in
`SNS_TOPIC_ARNS` (comma-separated ARNs, for bounce/complaint topics you set up
by hand on `/webhooks/sns/bounce` and `/webhooks/sns/complaint`). Messages from
any other topic get a 403 and are logged.

---

## IP Geolocation & Privacy

Opens, clicks and sign-ups are geolocated (country, region, city) from the
client IP with a MaxMind-format database. Mailer downloads it and refreshes it
daily into `GEOIP_DIR` (default `./data`, `/app/data` in Docker):

- **Default:** [DB-IP IP to City Lite](https://db-ip.com/db/download/ip-to-city-lite),
  no account needed. It is licensed under
  [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), which requires
  attribution, so reports show "IP geolocation by DB-IP (https://db-ip.com)".
- **MaxMind GeoLite2-City:** set `MAXMIND_ACCOUNT_ID` and `MAXMIND_LICENSE_KEY`.
- `GEOIP_AUTO_UPDATE=false` disables downloads, and `GEOIP_DB` points at a fixed
  `.mmdb` (City or Country edition).

Bot and Apple Mail Privacy Protection traffic is never geolocated.
`IP_STORAGE` controls how much of each client IP is stored (subscribers,
sessions): `truncate` (default; IPv4 /24, IPv6 /48), `full` or `none`.
`X-Forwarded-For` is trusted only from `TRUSTED_PROXIES` (backend default:
loopback only). List only proxies that **append** the real client address,
never the Next.js frontend: it forwards a client-supplied `X-Forwarded-For`
unchanged. In docker-compose, Next.js is the edge, so by default the backend
sees the frontend container's address for every request (per-IP limits and
geolocation become install-wide). In production, put a proxy that appends the
client address in front of port 3000 and set `TRUSTED_PROXIES` to the compose
network. The Helm chart trusts loopback and private ranges by default (its
ClusterIP Service is only reached through the Gateway, which appends the client
IP); narrow `config.trustedProxies` to the Gateway's pod CIDR if you ever expose
the Service directly. Login attempts are
also limited per account (email) and 2FA attempts per user, regardless of IP.

---

## GraphQL API

`POST /graphql`, authenticated by either:

- **Browser session:** the `mailer_session` cookie, plus the `x-mailer-csrf: 1`
  header and a matching `Origin`.
- **API key:** `X-Api-Key: mlr_…` or `Authorization: Bearer mlr_…`. Create keys
  under *Account → API keys*. The key is shown once, and you can restrict it
  to brands and scopes.

Errors carry `extensions.code`: `UNAUTHENTICATED`, `FORBIDDEN`, `NOT_FOUND`,
`VALIDATION` (plus `extensions.field`), `CONFLICT`, `RATE_LIMITED` or
`INTERNAL`. Live campaign progress is a subscription over `/graphql/ws`.

**Forms** are submitted server-to-server: `submitForm` accepts API keys only
(scope `forms:write`) and refuses browser sessions. Forms have no public
endpoint, hosted page or embed, so the site that collects the data validates
and rate-limits its visitors, then calls `submitForm` with the visitor's
details, consent, source and IP. Pass an `idempotencyKey` so a retry never
stores a submission twice. Binding a form to a list so that it subscribes
people also needs `subscribers:write` and `lists:read`; after that,
`forms:write` alone can submit to it. Someone who unsubscribed from the list
is only resubscribed with marketing consent.

## MCP (AI agents)

- **URL:** `{APP_URL}/v1/mcp` (streamable HTTP)
- **Auth:** `X-Api-Key: mlr_…`. Tools respect the key's brands and scopes.
- **Tools:** each declares a title and read-only, destructive, idempotent and
  open-world hints. Run `MAILER_API_KEY=… python3 backend/tests/test_all_mcp_tools.py`
  to exercise them all.

---

## Deployment

- **Images:** CI publishes `ghcr.io/<owner>/mailer-backend` and
  `ghcr.io/<owner>/mailer-frontend` (linux/amd64 and linux/arm64) on pushes to
  `main` and `v*` tags.
- **Kubernetes:** [`helm/mailer`](helm/mailer/README.md) runs one Deployment
  whose Pod holds both containers, exposed through an `HTTPRoute` (Gateway
  API) that sends backend paths straight to the Rust container. Postgres is
  external.

---

## License

[MIT](LICENSE)
