import "server-only"

import { GraphQLClient } from "graphql-request"
import { cookies, headers } from "next/headers"

import { getSdk, type Sdk } from "@/gql/sdk"
import { toRequestError } from "./errors"

/**
 * Typed SDK for Server Components. Talks to the backend directly, forwarding
 * the caller's cookies, client IP and an Origin matching APP_URL so the
 * backend's CSRF check passes for this server-to-server hop.
 */
export async function serverSdk(): Promise<Sdk> {
  const [cookieStore, headerStore] = await Promise.all([cookies(), headers()])
  const host = headerStore.get("x-forwarded-host") ?? headerStore.get("host") ?? "localhost:3000"
  const proto = headerStore.get("x-forwarded-proto") ?? "http"
  const origin = process.env.APP_URL?.replace(/\/$/, "") ?? `${proto}://${host}`
  const base = (process.env.BACKEND_URL ?? "http://localhost:8080").replace(/\/$/, "")

  const forward: Record<string, string> = {
    cookie: cookieStore.toString(),
    origin,
    "x-mailer-csrf": "1",
  }
  const forwardedFor = headerStore.get("x-forwarded-for") ?? headerStore.get("x-real-ip")
  if (forwardedFor) forward["x-forwarded-for"] = forwardedFor
  const ua = headerStore.get("user-agent")
  if (ua) forward["user-agent"] = ua

  const client = new GraphQLClient(`${base}/graphql`, { headers: forward, cache: "no-store" })
  return getSdk(client, async (action) => {
    try {
      return await action()
    } catch (error) {
      throw toRequestError(error)
    }
  })
}
