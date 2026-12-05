"use client"

import * as React from "react"
import Link from "next/link"
import { useRouter, useSearchParams } from "next/navigation"

import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Field, FieldDescription, FieldGroup, FieldLabel } from "@/components/ui/field"
import { InputOTP, InputOTPGroup, InputOTPSeparator, InputOTPSlot } from "@/components/ui/input-otp"
import { Spinner } from "@/components/ui/spinner"
import { sdk } from "@/lib/graphql/sdk"
import { FormError } from "./form-error"
import { safeNext } from "./safe-next"

export function TwoFactorForm() {
  const router = useRouter()
  const searchParams = useSearchParams()
  const next = safeNext(searchParams.get("next"))
  const [code, setCode] = React.useState("")
  const [error, setError] = React.useState<unknown>(null)
  const [pending, setPending] = React.useState(false)

  async function verify(value: string) {
    if (value.length !== 6 || pending) return
    setPending(true)
    setError(null)
    try {
      const { verifyTwoFactor } = await sdk().VerifyTwoFactor({ code: value })
      if (verifyTwoFactor.status === "OK") {
        router.replace(next)
        router.refresh()
      }
    } catch (err) {
      setError(err)
      setCode("")
    } finally {
      setPending(false)
    }
  }

  return (
    <Card>
      <CardHeader className="text-center">
        <CardTitle className="text-xl">Two-factor authentication</CardTitle>
        <CardDescription>Enter the 6-digit code from your authenticator app.</CardDescription>
      </CardHeader>
      <CardContent>
        <form
          onSubmit={(event) => {
            event.preventDefault()
            void verify(code)
          }}
        >
          <FieldGroup>
            <FormError error={error} />
            <Field className="items-center">
              <FieldLabel htmlFor="otp" className="sr-only">
                Verification code
              </FieldLabel>
              <InputOTP
                id="otp"
                maxLength={6}
                value={code}
                onChange={setCode}
                onComplete={(value: string) => void verify(value)}
                autoFocus
                inputMode="numeric"
                autoComplete="one-time-code"
              >
                <InputOTPGroup>
                  <InputOTPSlot index={0} />
                  <InputOTPSlot index={1} />
                  <InputOTPSlot index={2} />
                </InputOTPGroup>
                <InputOTPSeparator />
                <InputOTPGroup>
                  <InputOTPSlot index={3} />
                  <InputOTPSlot index={4} />
                  <InputOTPSlot index={5} />
                </InputOTPGroup>
              </InputOTP>
              <FieldDescription className="text-center">
                Lost your device? Contact the account owner to reset two-factor authentication.
              </FieldDescription>
            </Field>
            <Field>
              <Button type="submit" disabled={code.length !== 6 || pending}>
                {pending && <Spinner data-icon="inline-start" />}
                Verify
              </Button>
              <Button variant="ghost" render={<Link href="/login" />} nativeButton={false}>
                Back to sign in
              </Button>
            </Field>
          </FieldGroup>
        </form>
      </CardContent>
    </Card>
  )
}
