# mailer Helm chart

Runs Mailer as **one Deployment whose Pod has two containers**:

| Container | Port | Serves |
|-----------|------|--------|
| `frontend` (Next.js on bun) | 3000 | The UI and public subscribe/unsubscribe pages |
| `backend` (Rust) | 8080 | `/graphql` (+ `/graphql/ws`), `/v1/mcp`, tracking `/t` `/o` `/w`, `/webhooks`, `/uploads`, `/files`, one-click `POST /unsubscribe` |

Traffic enters through the **Gateway API** (`HTTPRoute`, optionally a chart-managed `Gateway`), not an Ingress. Backend paths are routed straight to port 8080, and everything else goes to the frontend. Inside the Pod, the frontend reaches the backend on `127.0.0.1:8080`.

## Prerequisites
- Kubernetes ≥ 1.27, with the Gateway API CRDs (v1) and a Gateway controller (Envoy Gateway, Istio, Cilium, NGINX Gateway Fabric, …).
- PostgreSQL 14+ reachable from the cluster.

## Install

```bash
helm install mailer ./helm/mailer \
  --set config.appUrl=https://mail.example.com \
  --set secrets.databaseUrl='postgres://mailer:pass@postgres:5432/mailer' \
  --set 'httpRoute.hostnames[0]=mail.example.com' \
  --set 'httpRoute.parentRefs[0].name=shared-gateway' \
  --set 'httpRoute.parentRefs[0].namespace=gateway-system'
```

To have the chart create its own Gateway instead:

```bash
--set gateway.create=true --set gateway.className=eg
```

Edit `gateway.listeners` to set the hostname and the TLS secret.

`SECRET_KEY` and the admin password are generated on the first install and kept across upgrades. To manage them yourself, set `secrets.existingSecret` to a Secret with these keys:
- `DATABASE_URL`
- `SECRET_KEY`
- `MAILER_ADMIN_EMAIL`
- `MAILER_ADMIN_PASSWORD`
- optionally `WEBHOOK_SECRET` (required to enable the SendGrid, Mailjet and Elastic Email webhooks; they answer 404 without it)

## Scaling notes
The chart defaults to `replicaCount: 1` with the `Recreate` strategy, for three reasons:
- the uploads volume is `ReadWriteOnce`
- MCP sessions are held in process memory
- login and subscribe rate limits are per process

Before scaling out:
- use a `ReadWriteMany` uploads claim (`persistence.uploads.existingClaim`)
- configure session affinity on the Gateway for `/v1/mcp`

## Long-lived connections
`/v1/mcp` (streamable HTTP/SSE) and `/graphql/ws` (campaign progress) keep connections open. If your Gateway applies a short default timeout, raise it with `httpRoute.backendTimeout`.
