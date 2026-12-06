"use client"

import * as React from "react"
import { useRouter } from "next/navigation"

import { ConfirmDialog } from "@/components/confirm-dialog"

/**
 * One guard for every way of leaving a page with unsaved work:
 * in-app links, programmatic navigation (`useGuardedRouter`), browser
 * Back/Forward (a sentinel history entry) and reload/close (`beforeunload`).
 * Pages register a blocker with `useNavigationBlocker`; before asking, the
 * guard tries each blocker's `flush` (save now) and only prompts if work is
 * still unsaved.
 */
interface Blocker {
  isDirty: () => boolean
  /** Try to persist now; resolve when done (rejections count as "still dirty"). */
  flush?: () => Promise<void>
}

interface GuardContextValue {
  register: (blocker: Blocker) => () => void
  notify: () => void
  navigate: (action: () => void) => Promise<void>
}

const GuardContext = React.createContext<GuardContextValue | null>(null)

const SENTINEL = "__mailerNavGuard"
const isSentinel = (state: unknown) => !!(state && typeof state === "object" && SENTINEL in state)

export function NavigationGuardProvider({ children }: { children: React.ReactNode }) {
  const router = useRouter()
  const blockers = React.useRef(new Set<Blocker>())
  const [version, setVersion] = React.useState(0)
  const [pending, setPending] = React.useState<(() => void) | null>(null)
  const sentinel = React.useRef(false)
  const ignorePop = React.useRef(0)

  const blocked = React.useCallback(() => [...blockers.current].some((b) => b.isDirty()), [])

  const flushAll = React.useCallback(async () => {
    for (const b of [...blockers.current]) {
      if (b.isDirty() && b.flush) {
        try {
          await b.flush()
        } catch {
          // Still dirty; the confirmation below decides.
        }
      }
    }
  }, [])

  const navigate = React.useCallback(
    async (action: () => void) => {
      if (blocked()) {
        await flushAll()
        // Let React commit the "saved" state the flush produced before re-checking.
        await new Promise((resolve) => setTimeout(resolve, 50))
      }
      if (!blocked()) {
        action()
        return
      }
      setPending(() => action)
    },
    [blocked, flushAll]
  )

  const value = React.useMemo<GuardContextValue>(
    () => ({
      register: (blocker) => {
        blockers.current.add(blocker)
        setVersion((v) => v + 1)
        return () => {
          blockers.current.delete(blocker)
          setVersion((v) => v + 1)
        }
      },
      notify: () => setVersion((v) => v + 1),
      navigate,
    }),
    [navigate]
  )

  // Reload / tab close.
  React.useEffect(() => {
    function onBeforeUnload(event: BeforeUnloadEvent) {
      if (blocked()) event.preventDefault()
    }
    window.addEventListener("beforeunload", onBeforeUnload)
    return () => window.removeEventListener("beforeunload", onBeforeUnload)
  }, [blocked])

  // In-app <a> clicks (next/link and plain anchors).
  React.useEffect(() => {
    function onClick(event: MouseEvent) {
      if (!blocked()) return
      if (event.defaultPrevented || event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return
      const anchor = (event.target as HTMLElement | null)?.closest("a[href]") as HTMLAnchorElement | null
      if (!anchor || anchor.target === "_blank" || anchor.hasAttribute("download")) return
      const url = new URL(anchor.href, window.location.href)
      if (url.origin !== window.location.origin) return
      if (url.pathname === window.location.pathname && url.search === window.location.search) return
      event.preventDefault()
      event.stopPropagation()
      void navigate(() => router.push(`${url.pathname}${url.search}${url.hash}`))
    }
    document.addEventListener("click", onClick, true)
    return () => document.removeEventListener("click", onClick, true)
  }, [blocked, navigate, router])

  // Back/Forward: keep a sentinel entry on top while dirty, so Back lands on
  // the same page and we can ask before really leaving.
  React.useEffect(() => {
    const dirty = blocked()
    if (dirty && !sentinel.current) {
      window.history.pushState({ [SENTINEL]: true }, "")
      sentinel.current = true
    } else if (!dirty && sentinel.current) {
      // Leave the sentinel entry in place: popping it here would race with a
      // navigation that is just starting. A stale sentinel only costs one extra
      // Back press on the same URL.
      sentinel.current = false
    }
  }, [version, blocked])

  React.useEffect(() => {
    function onPopState(event: PopStateEvent) {
      if (ignorePop.current > 0) {
        ignorePop.current -= 1
        return
      }
      if (!sentinel.current || isSentinel(event.state)) return
      // Back was pressed from the sentinel: we're on the page's own entry.
      sentinel.current = false
      if (!blocked()) {
        window.history.back()
        return
      }
      window.history.pushState({ [SENTINEL]: true }, "")
      sentinel.current = true
      void navigate(() => {
        sentinel.current = false
        ignorePop.current += 1
        window.history.go(-2)
      })
    }
    window.addEventListener("popstate", onPopState)
    return () => window.removeEventListener("popstate", onPopState)
  }, [blocked, navigate])

  return (
    <GuardContext.Provider value={value}>
      {children}
      <ConfirmDialog
        open={pending !== null}
        onOpenChange={(open) => !open && setPending(null)}
        title="Leave without saving?"
        description="Your latest edits couldn't be saved. If you leave now they will be lost."
        confirmLabel="Leave page"
        onConfirm={() => {
          const action = pending
          setPending(null)
          // Leaving on purpose: drop the sentinel bookkeeping and let it go.
          blockers.current.clear()
          action?.()
        }}
      />
    </GuardContext.Provider>
  )
}

/** Register unsaved work on the current page. */
export function useNavigationBlocker({ dirty, flush }: { dirty: boolean; flush?: () => Promise<void> }) {
  const ctx = React.useContext(GuardContext)
  const state = React.useRef({ dirty, flush })
  React.useEffect(() => {
    state.current = { dirty, flush }
    ctx?.notify()
  }, [ctx, dirty, flush])
  React.useEffect(() => {
    if (!ctx) return
    return ctx.register({
      isDirty: () => state.current.dirty,
      flush: () => state.current.flush?.() ?? Promise.resolve(),
    })
  }, [ctx])
}

/** `router.push` / `router.replace` that respect unsaved work. */
export function useGuardedRouter() {
  const router = useRouter()
  const ctx = React.useContext(GuardContext)
  return React.useMemo(
    () => ({
      push: (href: string) => (ctx ? void ctx.navigate(() => router.push(href)) : router.push(href)),
      replace: (href: string, options?: { scroll?: boolean }) =>
        ctx ? void ctx.navigate(() => router.replace(href, options)) : router.replace(href, options),
    }),
    [ctx, router]
  )
}
