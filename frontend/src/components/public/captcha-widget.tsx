"use client"

import * as React from "react"
import { useTheme } from "next-themes"

import type { SchemaCaptchaProvider } from "@/gql/sdk"

/**
 * Captcha widget for the hosted subscribe form (shadcn has no captcha
 * component). Loads the provider's script once, renders explicitly, and
 * exposes `reset()` so a failed submit can request a fresh token.
 */
export interface CaptchaHandle {
  reset: () => void
}

type WidgetApi = {
  render: (el: HTMLElement, opts: Record<string, unknown>) => string | number
  reset: (id?: string | number) => void
  remove?: (id: string | number) => void
}

declare global {
  interface Window {
    turnstile?: WidgetApi
    grecaptcha?: WidgetApi & { ready?: (cb: () => void) => void }
    __mailerCaptchaLoaded?: () => void
  }
}

const SCRIPTS: Record<Exclude<SchemaCaptchaProvider, "NONE">, string> = {
  TURNSTILE: "https://challenges.cloudflare.com/turnstile/v0/api.js?render=explicit&onload=__mailerCaptchaLoaded",
  RECAPTCHA: "https://www.google.com/recaptcha/api.js?render=explicit&onload=__mailerCaptchaLoaded",
}

const loaders = new Map<string, Promise<void>>()

function loadScript(provider: Exclude<SchemaCaptchaProvider, "NONE">): Promise<void> {
  const ready = () => (provider === "TURNSTILE" ? !!window.turnstile : !!window.grecaptcha?.render)
  if (ready()) return Promise.resolve()
  const existing = loaders.get(provider)
  if (existing) return existing
  const promise = new Promise<void>((resolve, reject) => {
    window.__mailerCaptchaLoaded = () => resolve()
    const script = document.createElement("script")
    script.src = SCRIPTS[provider]
    script.async = true
    script.defer = true
    script.onerror = () => {
      loaders.delete(provider)
      reject(new Error("Couldn't load the captcha."))
    }
    document.head.appendChild(script)
  })
  loaders.set(provider, promise)
  return promise
}

export const CaptchaWidget = React.forwardRef<
  CaptchaHandle,
  {
    provider: SchemaCaptchaProvider
    siteKey: string
    onToken: (token: string | null) => void
    onError?: (message: string) => void
  }
>(function CaptchaWidget({ provider, siteKey, onToken, onError }, ref) {
  const containerRef = React.useRef<HTMLDivElement>(null)
  const widgetId = React.useRef<string | number | null>(null)
  const { resolvedTheme } = useTheme()
  const theme = resolvedTheme === "dark" ? "dark" : "light"
  const callbacks = React.useRef({ onToken, onError })
  React.useEffect(() => {
    callbacks.current = { onToken, onError }
  })

  React.useImperativeHandle(ref, () => ({
    reset: () => {
      const api = provider === "TURNSTILE" ? window.turnstile : window.grecaptcha
      if (api && widgetId.current !== null) api.reset(widgetId.current)
      callbacks.current.onToken(null)
    },
  }))

  React.useEffect(() => {
    if (provider === "NONE" || !siteKey || !containerRef.current) return
    const el = containerRef.current
    let cancelled = false
    loadScript(provider)
      .then(() => {
        if (cancelled) return
        const common = {
          sitekey: siteKey,
          theme,
          callback: (token: string) => callbacks.current.onToken(token),
          "expired-callback": () => callbacks.current.onToken(null),
          "error-callback": () => {
            callbacks.current.onToken(null)
            callbacks.current.onError?.("The captcha couldn't verify you. Please try again.")
          },
        }
        el.innerHTML = ""
        widgetId.current =
          provider === "TURNSTILE" ? window.turnstile!.render(el, common) : window.grecaptcha!.render(el, common)
      })
      .catch((error: Error) => callbacks.current.onError?.(error.message))
    return () => {
      cancelled = true
      const api = provider === "TURNSTILE" ? window.turnstile : window.grecaptcha
      if (widgetId.current !== null && api?.remove) api.remove(widgetId.current)
      widgetId.current = null
      el.innerHTML = ""
    }
    // Re-render when the theme changes so the widget matches next-themes.
  }, [provider, siteKey, theme])

  if (provider === "NONE" || !siteKey) return null
  return <div ref={containerRef} className="min-h-16" />
})
