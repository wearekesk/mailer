"use client"

import * as React from "react"
import { CheckIcon, CopyIcon } from "lucide-react"

import { Button } from "@/components/ui/button"
import { toast } from "@/components/ui/toast"

export function CopyButton({
  value,
  label = "Copy",
  iconOnly = false,
  variant = "outline",
  size,
}: {
  value: string
  label?: string
  iconOnly?: boolean
  variant?: React.ComponentProps<typeof Button>["variant"]
  size?: React.ComponentProps<typeof Button>["size"]
}) {
  const [copied, setCopied] = React.useState(false)

  async function copy() {
    try {
      await navigator.clipboard.writeText(value)
      setCopied(true)
      toast.add({ title: "Copied to clipboard", type: "success" })
      setTimeout(() => setCopied(false), 1500)
    } catch {
      toast.add({ title: "Couldn't copy", description: "Your browser blocked clipboard access.", type: "error" })
    }
  }

  const Icon = copied ? CheckIcon : CopyIcon
  if (iconOnly) {
    return (
      <Button variant={variant} size={size ?? "icon-sm"} onClick={copy} aria-label={label}>
        <Icon />
      </Button>
    )
  }
  return (
    <Button variant={variant} size={size ?? "sm"} onClick={copy}>
      <Icon data-icon="inline-start" />
      {copied ? "Copied" : label}
    </Button>
  )
}
