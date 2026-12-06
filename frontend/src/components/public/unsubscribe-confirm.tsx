"use client"

import { safeRedirectUrl } from "./safe-redirect"
import * as React from "react"
import Link from "next/link"
import { useRouter } from "next/navigation"

import { Button } from "@/components/ui/button"
import { Spinner } from "@/components/ui/spinner"
import { sdk } from "@/lib/graphql/sdk"
import { FormError } from "@/components/auth/form-error"

export function UnsubscribeConfirm({
  listToken,
  subscriberToken,
}: {
  listToken: string
  subscriberToken: string
}) {
  const router = useRouter()
  const [pending, setPending] = React.useState(false)
  const [error, setError] = React.useState<unknown>(null)

  async function unsubscribe() {
    setPending(true)
    setError(null)
    try {
      const { unsubscribe } = await sdk().PublicUnsubscribe({ listToken, subscriberToken })
      const redirect = safeRedirectUrl(unsubscribe.redirectUrl)
      if (redirect) {
        window.location.assign(redirect)
        return
      }
      router.replace(
        `/unsubscribe/success?l=${encodeURIComponent(listToken)}&s=${encodeURIComponent(subscriberToken)}`
      )
    } catch (err) {
      setError(err)
      setPending(false)
    }
  }

  return (
    <div className="flex w-full flex-col gap-3">
      <FormError error={error} />
      <Button variant="destructive" onClick={() => void unsubscribe()} disabled={pending}>
        {pending && <Spinner data-icon="inline-start" />}
        Unsubscribe
      </Button>
      <Button
        variant="ghost"
        render={
          <Link
            href={`/subscription/${encodeURIComponent(listToken)}/${encodeURIComponent(subscriberToken)}`}
          />
        }
        nativeButton={false}
      >
        Manage preferences instead
      </Button>
    </div>
  )
}
