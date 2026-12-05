"use client"

import * as React from "react"
import dynamic from "next/dynamic"
import { MonitorSmartphoneIcon } from "lucide-react"

import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert"
import { Skeleton } from "@/components/ui/skeleton"
import { useIsMobile } from "@/hooks/use-mobile"
import type { EmailEditorHandle, EmailEditorProps } from "./email-editor"

const EmailEditorClient = dynamic(() => import("./email-editor").then((m) => m.EmailEditor), {
  ssr: false,
  loading: () => <Skeleton className="size-full rounded-none" />,
})

/**
 * The editor, client-only, with a shadcn notice on small screens. Give the
 * parent a definite height (e.g. `h-[calc(100svh-…)]`).
 */
export const EmailEditorLazy = React.forwardRef<EmailEditorHandle, EmailEditorProps>(
  function EmailEditorLazy(props, ref) {
    const isMobile = useIsMobile()
    if (isMobile) {
      return (
        <div className="p-4">
          <Alert>
            <MonitorSmartphoneIcon />
            <AlertTitle>The email editor needs a larger screen</AlertTitle>
            <AlertDescription>
              Open this page on a tablet or desktop (768px or wider) to design the email. You can still
              edit details, audience and scheduling here.
            </AlertDescription>
          </Alert>
        </div>
      )
    }
    return <EmailEditorClient ref={ref} {...props} />
  }
)

export type { EmailContent, EmailEditorHandle, EmailEditorProps } from "./email-editor"
