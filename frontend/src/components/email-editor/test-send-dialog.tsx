"use client"

import * as React from "react"
import { MailIcon, SendIcon } from "lucide-react"

import { Button } from "@/components/ui/button"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog"
import { Field, FieldDescription, FieldError, FieldGroup, FieldLabel } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Spinner } from "@/components/ui/spinner"
import type { SchemaSendTestEmailInput } from "@/gql/sdk"
import { useSdkMutation } from "@/lib/graphql/hooks"

/** "Send a test" button + recipients dialog for any email body. */
export function TestSendDialog({
  input,
  disabled,
  size = "default",
}: {
  /** Everything but the recipients; read when sending. */
  input: () => Omit<SchemaSendTestEmailInput, "recipients">
  disabled?: boolean
  size?: "default" | "sm"
}) {
  const [open, setOpen] = React.useState(false)
  const [value, setValue] = React.useState("")
  const recipients = value
    .split(/[,\s]+/)
    .map((v) => v.trim())
    .filter(Boolean)
  const invalid = recipients.some((r) => !/^[^@\s]+@[^@\s]+\.[^@\s]+$/.test(r)) || recipients.length > 5
  const send = useSdkMutation("SendTestEmail", {
    successMessage: "Test email sent",
    onSuccess: () => setOpen(false),
  })
  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger render={<Button variant="outline" size={size} disabled={disabled} />}>
        <MailIcon data-icon="inline-start" />
        Send a test
      </DialogTrigger>
      <DialogContent className="sm:max-w-md">
        <DialogHeader>
          <DialogTitle>Send a test email</DialogTitle>
          <DialogDescription>Personalization tags are filled with sample data.</DialogDescription>
        </DialogHeader>
        <FieldGroup>
          <Field data-invalid={(invalid && value.length > 0) || undefined}>
            <FieldLabel htmlFor="test-recipients">Recipients</FieldLabel>
            <Input
              id="test-recipients"
              placeholder="you@example.com, teammate@example.com"
              value={value}
              aria-invalid={(invalid && value.length > 0) || undefined}
              onChange={(e) => setValue(e.target.value)}
            />
            <FieldDescription>Up to 5 addresses, separated by commas.</FieldDescription>
            {invalid && value.length > 0 && <FieldError>Check the email addresses (max 5).</FieldError>}
          </Field>
        </FieldGroup>
        <DialogFooter>
          <Button variant="outline" onClick={() => setOpen(false)}>
            Cancel
          </Button>
          <Button
            disabled={!recipients.length || invalid || send.isPending}
            onClick={() => send.mutate({ input: { ...input(), recipients } })}
          >
            {send.isPending ? <Spinner data-icon="inline-start" /> : <SendIcon data-icon="inline-start" />}
            Send test
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
