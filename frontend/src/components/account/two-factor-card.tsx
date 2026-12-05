"use client"

import * as React from "react"
import { ShieldCheckIcon, ShieldIcon } from "lucide-react"

import { CopyButton } from "@/components/copy-button"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"
import { Field, FieldDescription, FieldGroup, FieldLabel } from "@/components/ui/field"
import { Item, ItemActions, ItemContent, ItemDescription, ItemMedia, ItemTitle } from "@/components/ui/item"
import { Spinner } from "@/components/ui/spinner"
import type { AccountBeginTotpEnrollmentMutation } from "@/gql/sdk"
import { useSdkMutation } from "@/lib/graphql/hooks"
import { OtpInput } from "./otp-input"

type Enrollment = AccountBeginTotpEnrollmentMutation["beginTotpEnrollment"]

export function TwoFactorCard({ enabled }: { enabled: boolean }) {
  const [enrollment, setEnrollment] = React.useState<Enrollment | null>(null)
  const [disableOpen, setDisableOpen] = React.useState(false)
  const [code, setCode] = React.useState("")

  const begin = useSdkMutation("AccountBeginTotpEnrollment", {
    onSuccess: (data) => {
      setCode("")
      setEnrollment(data.beginTotpEnrollment)
    },
  })
  const confirm = useSdkMutation("AccountConfirmTotp", {
    invalidate: ["AccountMe", "Me"],
    successMessage: "Two-factor authentication enabled",
    onSuccess: () => setEnrollment(null),
    onError: () => setCode(""),
  })
  const disable = useSdkMutation("AccountDisableTotp", {
    invalidate: ["AccountMe", "Me"],
    successMessage: "Two-factor authentication disabled",
    onSuccess: () => setDisableOpen(false),
    onError: () => setCode(""),
  })

  return (
    <Card>
      <CardHeader>
        <CardTitle>Two-factor authentication</CardTitle>
        <CardDescription>Require a code from an authenticator app when signing in.</CardDescription>
        <CardAction>
          {enabled ? <Badge>Enabled</Badge> : <Badge variant="outline">Off</Badge>}
        </CardAction>
      </CardHeader>
      <CardContent>
        <Item variant="outline">
          <ItemMedia variant="icon">{enabled ? <ShieldCheckIcon /> : <ShieldIcon />}</ItemMedia>
          <ItemContent>
            <ItemTitle>Authenticator app</ItemTitle>
            <ItemDescription>
              {enabled
                ? "Your account is protected with time-based one-time codes."
                : "Use 1Password, Google Authenticator, Authy or similar."}
            </ItemDescription>
          </ItemContent>
          <ItemActions>
            {enabled ? (
              <Button
                variant="outline"
                size="sm"
                onClick={() => {
                  setCode("")
                  setDisableOpen(true)
                }}
              >
                Disable
              </Button>
            ) : (
              <Button size="sm" onClick={() => begin.mutate(undefined)} disabled={begin.isPending}>
                {begin.isPending && <Spinner data-icon="inline-start" />}
                Set up
              </Button>
            )}
          </ItemActions>
        </Item>
      </CardContent>

      <Dialog open={enrollment !== null} onOpenChange={(open) => !open && setEnrollment(null)}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Set up two-factor authentication</DialogTitle>
            <DialogDescription>Scan the QR code with your authenticator app, then enter the 6-digit code.</DialogDescription>
          </DialogHeader>
          {enrollment && (
            <FieldGroup>
              <div className="flex justify-center">
                {/* eslint-disable-next-line @next/next/no-img-element */}
                <img
                  src={`data:image/svg+xml;utf8,${encodeURIComponent(enrollment.qrSvg)}`}
                  alt="QR code for your authenticator app"
                  className="size-48 rounded-lg border bg-background p-2"
                />
              </div>
              <Field>
                <FieldLabel>Can&apos;t scan? Enter this key manually</FieldLabel>
                <div className="flex items-center gap-2">
                  <code className="min-w-0 flex-1 truncate rounded-md bg-muted px-2 py-1 font-mono text-sm">
                    {enrollment.secret}
                  </code>
                  <CopyButton value={enrollment.secret} iconOnly label="Copy secret" />
                </div>
              </Field>
              <Field className="items-center">
                <FieldLabel htmlFor="totp-confirm">Verification code</FieldLabel>
                <OtpInput
                  id="totp-confirm"
                  value={code}
                  onChange={setCode}
                  onComplete={(value) => confirm.mutate({ code: value })}
                />
                <FieldDescription>Codes refresh every 30 seconds.</FieldDescription>
              </Field>
            </FieldGroup>
          )}
          <DialogFooter>
            <Button variant="outline" onClick={() => setEnrollment(null)}>
              Cancel
            </Button>
            <Button
              onClick={() => confirm.mutate({ code })}
              disabled={code.length !== 6 || confirm.isPending}
            >
              {confirm.isPending && <Spinner data-icon="inline-start" />}
              Enable
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <Dialog open={disableOpen} onOpenChange={setDisableOpen}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Disable two-factor authentication?</DialogTitle>
            <DialogDescription>Enter a current code from your authenticator app to confirm.</DialogDescription>
          </DialogHeader>
          <Field className="items-center">
            <FieldLabel htmlFor="totp-disable" className="sr-only">
              Verification code
            </FieldLabel>
            <OtpInput id="totp-disable" value={code} onChange={setCode} />
          </Field>
          <DialogFooter>
            <Button variant="outline" onClick={() => setDisableOpen(false)}>
              Cancel
            </Button>
            <Button
              variant="destructive"
              onClick={() => disable.mutate({ code })}
              disabled={code.length !== 6 || disable.isPending}
            >
              {disable.isPending && <Spinner data-icon="inline-start" />}
              Disable
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </Card>
  )
}
