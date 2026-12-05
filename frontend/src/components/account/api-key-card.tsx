"use client"

import * as React from "react"
import { EyeIcon, EyeOffIcon, RefreshCwIcon } from "lucide-react"

import { ConfirmDialog } from "@/components/confirm-dialog"
import { CopyButton } from "@/components/copy-button"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "@/components/ui/card"
import { Field, FieldDescription, FieldLabel } from "@/components/ui/field"
import { InputGroup, InputGroupAddon, InputGroupButton, InputGroupInput } from "@/components/ui/input-group"
import { useSdkMutation } from "@/lib/graphql/hooks"

export function ApiKeyCard({ apiKey }: { apiKey: string | null }) {
  const [revealed, setRevealed] = React.useState(false)
  const regenerate = useSdkMutation("AccountRegenerateApiKey", {
    invalidate: ["AccountMe"],
    successMessage: "New API key generated",
    onSuccess: () => setRevealed(true),
  })
  const key = apiKey ?? ""
  const masked = key ? `${key.slice(0, 4)}${"•".repeat(Math.max(8, key.length - 8))}${key.slice(-4)}` : ""

  return (
    <Card>
      <CardHeader>
        <CardTitle>API key</CardTitle>
        <CardDescription>
          Authenticate GraphQL and MCP requests with the <code className="font-mono">X-Api-Key</code> header.
        </CardDescription>
      </CardHeader>
      <CardContent>
        <Field>
          <FieldLabel htmlFor="api-key">Key</FieldLabel>
          <InputGroup>
            <InputGroupInput
              id="api-key"
              readOnly
              className="font-mono"
              value={revealed ? key : masked}
              placeholder="No API key yet"
            />
            <InputGroupAddon align="inline-end">
              <InputGroupButton
                size="icon-xs"
                onClick={() => setRevealed((r) => !r)}
                aria-label={revealed ? "Hide API key" : "Reveal API key"}
                disabled={!key}
              >
                {revealed ? <EyeOffIcon /> : <EyeIcon />}
              </InputGroupButton>
            </InputGroupAddon>
          </InputGroup>
          <FieldDescription>Treat this like a password. Anyone with it has full account access.</FieldDescription>
        </Field>
      </CardContent>
      <CardFooter className="justify-end gap-2 border-t">
        {key && <CopyButton value={key} label="Copy key" />}
        <ConfirmDialog
          trigger={
            <Button variant="outline" size="sm">
              <RefreshCwIcon data-icon="inline-start" />
              Regenerate
            </Button>
          }
          title="Regenerate API key?"
          description="The current key stops working immediately. Update every integration that uses it."
          confirmLabel="Regenerate"
          onConfirm={() => regenerate.mutateAsync(undefined)}
        />
      </CardFooter>
    </Card>
  )
}
