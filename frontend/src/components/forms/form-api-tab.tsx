"use client"

import * as React from "react"
import { ServerIcon } from "lucide-react"

import { CopyButton } from "@/components/copy-button"
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert"
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Field, FieldDescription, FieldGroup, FieldLabel } from "@/components/ui/field"
import { InputGroup, InputGroupAddon, InputGroupInput, InputGroupTextarea } from "@/components/ui/input-group"
import type { FormDetailFieldsFragment } from "@/gql/sdk"
import { exampleCurl, exampleVariables, SUBMIT_MUTATION } from "./form-utils"

const noop = () => () => {}

/** The app's origin in the browser; empty while rendering on the server. */
function useOrigin() {
  return React.useSyncExternalStore(
    noop,
    () => window.location.origin,
    () => ""
  )
}

function CodeField({
  id,
  label,
  description,
  value,
  rows,
}: {
  id: string
  label: string
  description?: string
  value: string
  rows: number
}) {
  return (
    <Field>
      <FieldLabel htmlFor={id}>{label}</FieldLabel>
      <InputGroup>
        <InputGroupTextarea id={id} readOnly rows={rows} value={value} className="font-mono text-xs" />
        <InputGroupAddon align="block-end" className="justify-end">
          <CopyButton value={value} />
        </InputGroupAddon>
      </InputGroup>
      {description && <FieldDescription>{description}</FieldDescription>}
    </Field>
  )
}

export function FormApiTab({ form }: { form: FormDetailFieldsFragment }) {
  const origin = useOrigin()
  const variables = exampleVariables(form)
  const variablesJson = JSON.stringify(variables, null, 2)

  return (
    <div className="flex flex-col gap-6">
      <Alert>
        <ServerIcon />
        <AlertTitle>Submit from your server</AlertTitle>
        <AlertDescription>
          Your website receives the person&apos;s form and your server calls <code className="font-mono">submitForm</code>{" "}
          with an API key that has the Forms write scope. Browsers can&apos;t submit, so keep the key on your server.
        </AlertDescription>
      </Alert>
      <Card>
        <CardHeader>
          <CardTitle>Form ID</CardTitle>
          <CardDescription>Pass it as <code className="font-mono">formId</code>.</CardDescription>
        </CardHeader>
        <CardContent>
          <Field>
            <FieldLabel htmlFor="form-api-id" className="sr-only">
              Form ID
            </FieldLabel>
            <InputGroup>
              <InputGroupInput id="form-api-id" readOnly value={form.id} className="font-mono" />
              <InputGroupAddon align="inline-end">
                <CopyButton value={form.id} iconOnly variant="ghost" label="Copy form ID" />
              </InputGroupAddon>
            </InputGroup>
          </Field>
        </CardContent>
      </Card>
      <Card>
        <CardHeader>
          <CardTitle>Example request</CardTitle>
          <CardDescription>
            Values go under <code className="font-mono">fields</code>, keyed by field name. Send the same{" "}
            <code className="font-mono">idempotencyKey</code> when you retry, so a submission is stored once.
          </CardDescription>
        </CardHeader>
        <CardContent>
          <FieldGroup>
            <CodeField id="form-api-mutation" label="Mutation" value={SUBMIT_MUTATION} rows={8} />
            <CodeField id="form-api-variables" label="Variables" value={variablesJson} rows={14} />
            <CodeField
              id="form-api-curl"
              label="curl"
              description="Set MAILER_API_KEY to a key that has the Forms write scope."
              value={exampleCurl(origin, variables)}
              rows={14}
            />
          </FieldGroup>
        </CardContent>
      </Card>
    </div>
  )
}
