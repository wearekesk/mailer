/** A list-configured redirect we may follow: absolute http(s) URLs only (no `javascript:` etc.). */
export function safeRedirectUrl(url: string | null | undefined): string | null {
  if (!url) return null
  try {
    const parsed = new URL(url, typeof window !== "undefined" ? window.location.href : undefined)
    return parsed.protocol === "http:" || parsed.protocol === "https:" ? parsed.toString() : null
  } catch {
    return null
  }
}
