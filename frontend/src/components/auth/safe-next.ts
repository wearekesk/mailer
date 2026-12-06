/**
 * Only allow same-origin relative redirect targets for `?next=`.
 *
 * Rejects backslashes and control characters up front (browsers treat `\`
 * as `/` and strip tabs/newlines, so `/\evil.com` or `/\t/evil.com` would
 * otherwise become protocol-relative), then resolves against our origin and
 * keeps only path, query and hash when the origin is unchanged.
 */
export function safeNext(
  next: string | null | undefined,
  fallback = "/",
  origin: string = typeof window !== "undefined" ? window.location.origin : "http://localhost"
): string {
  if (!next) return fallback
  // eslint-disable-next-line no-control-regex
  if (/[\\\u0000-\u001f\u007f]/.test(next)) return fallback
  if (!next.startsWith("/") || next.startsWith("//")) return fallback
  let url: URL
  let base: URL
  try {
    base = new URL(origin)
    url = new URL(next, base)
  } catch {
    return fallback
  }
  if (url.origin !== base.origin) return fallback
  return `${url.pathname}${url.search}${url.hash}`
}
