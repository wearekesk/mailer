# REST file endpoints used by the frontend

Binary and HTML bodies are not GraphQL. The Rust backend serves them under
`/files/...` (proxied by Next.js on the same origin). Every endpoint is
**session-checked** (the `mailer_session` cookie, or `X-Api-Key`) and must
apply the same brand-scope authorization as GraphQL (unknown/foreign ids →
404). URL builders live in `src/lib/files.ts`.

| Method | Path | Body | Used by |
| --- | --- | --- | --- |
| GET | `/files/lists/{listId}/subscribers.csv?status=` | CSV; optional `status` = `active\|unconfirmed\|unsubscribed\|bounced\|complained` | Lists index, list subscribers tab |
| GET | `/files/segments/{segmentId}/members.csv` | CSV | Segments tab |
| GET | `/files/forms/{formId}/submissions.csv` | CSV of a form's submissions (one column per form field) | Forms index, form submissions tab |
| GET | `/files/imports/{jobId}/skipped.csv` | CSV of skipped rows (email, reason) | Import tab (fallback when `ImportJob.skippedRowsUrl` is null) |
| GET | `/files/samples/subscribers.csv` | Example import CSV (email,name,custom…) | Import tab |
| GET | `/files/brands/{brandId}/campaigns.csv` | CSV | Campaigns list |
| GET | `/files/brands/{brandId}/suppression.csv` | CSV | Deliverability → Suppression list |
| GET | `/files/brands/{brandId}/blocked-domains.csv` | CSV | Deliverability → Blocked domains |
| GET | `/files/campaigns/{campaignId}/report.csv` | CSV | Campaign report |
| GET | `/files/campaigns/{campaignId}/preview` | `text/html` rendered email (sample personalization) | Campaign report preview, `Campaign.previewUrl` |
| GET | `/files/templates/{templateId}/preview` | `text/html` | Template gallery thumbnails (sandboxed iframes), template editor "Preview", `Template.previewUrl` |
| GET | `/files/autoresponder-emails/{aresEmailId}/preview` | `text/html` | Autoresponder email preview, `AutoresponderEmail.previewUrl` |
| GET | `/files/autoresponder-emails/{aresEmailId}/report.csv` | CSV | Autoresponder email report |

Notes for the backend:

- CSV responses: `Content-Type: text/csv; charset=utf-8` and
  `Content-Disposition: attachment; filename="…"`.
- HTML previews are embedded in `<iframe sandbox="">` on the same origin; do
  not send `X-Frame-Options: DENY` for these (use `SAMEORIGIN` or
  `frame-ancestors 'self'`).
- Other backend paths proxied by Next.js (not called by UI code): `/graphql`,
  `/graphql/ws`, `/t/*`, `/o/*`, `/w/*`, `/webhooks/*`, `/uploads/*`,
  `/v1/mcp`, `/healthz`, and `POST /unsubscribe/{list}/{sub}` (RFC 8058).
