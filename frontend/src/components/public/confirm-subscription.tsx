"use client"

import { safeRedirectUrl } from "./safe-redirect"
import * as React from "react"
import { CircleCheckIcon, RotateCcwIcon } from "lucide-react"

import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert"
import { Button } from "@/components/ui/button"
import { Spinner } from "@/components/ui/spinner"
import type { PublicConfirmSubscriptionMutation } from "@/gql/sdk"
import { sdk } from "@/lib/graphql/sdk"
import { FormError } from "@/components/auth/form-error"
import { PublicCard } from "./public-card"

type Result = PublicConfirmSubscriptionMutation["confirmSubscription"]

/**
 * Confirms in the browser after load (rather than during the server GET) so
 * link scanners that prefetch email links don't confirm on the user's behalf.
 */
export function ConfirmSubscription({ listToken, subscriberToken }: { listToken: string; subscriberToken: string }) {
  const [result, setResult] = React.useState<Result | null>(null)
  const [error, setError] = React.useState<unknown>(null)
  const [pending, setPending] = React.useState(true)

  const confirm = React.useCallback(async () => {
    setPending(true)
    setError(null)
    try {
      const { confirmSubscription } = await sdk().PublicConfirmSubscription({ listToken, subscriberToken })
      const redirect = safeRedirectUrl(confirmSubscription.redirectUrl)
      if (confirmSubscription.ok && redirect) {
        window.location.assign(redirect)
        return
      }
      setResult(confirmSubscription)
    } catch (err) {
      setError(err)
    } finally {
      setPending(false)
    }
  }, [listToken, subscriberToken])

  React.useEffect(() => {
    const id = setTimeout(() => void confirm(), 0)
    return () => clearTimeout(id)
  }, [confirm])

  if (pending) {
    return (
      <PublicCard title="Confirming your subscription…">
        <div className="flex justify-center py-4">
          <Spinner />
        </div>
      </PublicCard>
    )
  }

  if (result?.ok) {
    return (
      <PublicCard brand={result.brand} title="Subscription confirmed">
        <Alert>
          <CircleCheckIcon />
          <AlertTitle>You&apos;re all set</AlertTitle>
          <AlertDescription>
            You&apos;re now subscribed{result.listName ? ` to ${result.listName}` : ""}. Thanks for confirming!
          </AlertDescription>
        </Alert>
      </PublicCard>
    )
  }

  return (
    <PublicCard
      brand={result?.brand}
      title="We couldn't confirm your subscription"
      description="The link may have expired. Try again or subscribe once more."
      footer={
        <Button variant="outline" className="w-full" onClick={() => void confirm()}>
          <RotateCcwIcon data-icon="inline-start" />
          Try again
        </Button>
      }
    >
      <FormError error={error} />
    </PublicCard>
  )
}
