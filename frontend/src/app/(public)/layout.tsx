import type * as React from "react"

/** Public subscriber-facing pages: no app shell, centered card. */
export default function PublicLayout({ children }: { children: React.ReactNode }) {
  return (
    <div className="flex min-h-svh flex-col items-center justify-center gap-6 bg-muted p-6 md:p-10">
      <div className="flex w-full max-w-md flex-col gap-6">{children}</div>
      <p className="text-xs text-muted-foreground">Powered by Mailer</p>
    </div>
  )
}
