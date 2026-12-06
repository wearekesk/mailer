import { NextResponse, type NextRequest } from "next/server"

export const SESSION_COOKIE = "mailer_session"
/** Request header carrying the requested path to Server Components. */
export const PATH_HEADER = "x-mailer-path"

/** Path prefixes served by the Rust backend. */
const BACKEND_PREFIXES = [
  "/graphql",
  "/t/",
  "/o/",
  "/w/",
  "/webhooks/",
  "/uploads/",
  "/files/",
  "/v1/mcp",
  "/healthz",
  // Plain HTML signup forms embedded on customer sites POST here.
  "/forms/",
]

/** Routes that render without a session. */
const PUBLIC_PREFIXES = [
  "/login",
  "/forgot-password",
  "/reset-password",
  "/subscribe/",
  "/confirm",
  "/unsubscribe",
  "/subscription/",
  "/delete-data",
  "/data-deletion",
]

/** Read per request so the standalone image follows the runtime env. */
function backendUrl() {
  return (process.env.BACKEND_URL ?? "http://localhost:8080").replace(/\/$/, "")
}

function isBackendRequest(request: NextRequest) {
  const { pathname } = request.nextUrl
  if (BACKEND_PREFIXES.some((p) => pathname === p.replace(/\/$/, "") || pathname.startsWith(p))) {
    return true
  }
  // RFC 8058 one-click unsubscribe (List-Unsubscribe-Post) is handled by Rust;
  // the GET renders the Next.js confirmation page.
  return request.method === "POST" && pathname.startsWith("/unsubscribe/")
}

export function proxy(request: NextRequest) {
  const { pathname, search } = request.nextUrl

  if (isBackendRequest(request)) {
    return NextResponse.rewrite(new URL(`${pathname}${search}`, backendUrl()))
  }

  // Static files from /public.
  if (/\.[a-z0-9]+$/i.test(pathname)) {
    return NextResponse.next()
  }

  if (PUBLIC_PREFIXES.some((p) => pathname.startsWith(p))) {
    return NextResponse.next()
  }

  if (!request.cookies.has(SESSION_COOKIE)) {
    const login = new URL("/login", request.url)
    if (pathname !== "/") {
      login.searchParams.set("next", `${pathname}${search}`)
    }
    return NextResponse.redirect(login)
  }

  // Let the (app) layout send an expired session back here after login.
  const headers = new Headers(request.headers)
  headers.set(PATH_HEADER, `${pathname}${search}`)
  return NextResponse.next({ request: { headers } })
}

export const config = {
  matcher: [
    // Everything except Next internals.
    "/((?!_next/static|_next/image|favicon.ico).*)",
  ],
}
