import { CircleAlertIcon } from "lucide-react"

import { Alert, AlertDescription } from "@/components/ui/alert"
import { errorMessage } from "@/lib/graphql/errors"

/** Top-of-form error callout for request failures (rate limits, bad credentials…). */
export function FormError({ error }: { error: unknown }) {
  if (!error) return null
  return (
    <Alert variant="destructive">
      <CircleAlertIcon />
      <AlertDescription>{errorMessage(error)}</AlertDescription>
    </Alert>
  )
}
