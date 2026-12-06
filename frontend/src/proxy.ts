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

/** Public pages whose POSTs go to the backend. */
const LEGACY_POST_PREFIXES = ["/unsubscribe/", "/subscribe/", "/delete/"]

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
  // POSTs to these public pages are handled by Rust; the GETs render the
  // Next.js pages. /unsubscribe: RFC 8058 one-click (List-Unsubscribe-Post).
  // /subscribe and /delete: HTML forms embedded on customer sites before
  // the /forms/ endpoints existed.
  return (
    request.method === "POST" &&
    LEGACY_POST_PREFIXES.some((p) => pathname.startsWith(p))
  )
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
