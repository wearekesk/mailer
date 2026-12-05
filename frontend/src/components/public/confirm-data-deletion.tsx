"use client"

import * as React from "react"
import { CircleCheckIcon } from "lucide-react"

import { FormError } from "@/components/auth/form-error"
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert"
import { Button } from "@/components/ui/button"
import { Field, FieldGroup } from "@/components/ui/field"
import { Spinner } from "@/components/ui/spinner"
import { sdk } from "@/lib/graphql/sdk"

/**
 * Deletion only happens on an explicit click, never on page load, so email
 * link scanners that prefetch the URL can't trigger it.
 */
export function ConfirmDataDeletion({ token }: { token: string }) {
  const [state, setState] = React.useState<"idle" | "pending" | "done">("idle")
  const [error, setError] = React.useState<unknown>(null)

  async function confirm() {
    setError(null)
    setState("pending")
    try {
      await sdk().PublicConfirmDataDeletion({ token })
      setState("done")
    } catch (err) {
      setError(err)
      setState("idle")
    }
  }

  if (state === "done") {
    return (
      <Alert>
        <CircleCheckIcon />
        <AlertTitle>Your data was deleted</AlertTitle>
        <AlertDescription>You won&apos;t receive any more emails from these lists.</AlertDescription>
      </Alert>
    )
  }

  return (
    <FieldGroup>
      <FormError error={error} />
      <Field>
        <Button variant="destructive" onClick={confirm} disabled={state === "pending"}>
          {state === "pending" && <Spinner data-icon="inline-start" />}
          Delete my data
        </Button>
      </Field>
    </FieldGroup>
  )
}
