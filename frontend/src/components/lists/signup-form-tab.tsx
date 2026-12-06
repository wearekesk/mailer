"use client"

import { ExternalLinkIcon } from "lucide-react"

import { CopyButton } from "@/components/copy-button"
import { Button } from "@/components/ui/button"
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Field, FieldDescription, FieldGroup, FieldLabel } from "@/components/ui/field"
import { InputGroup, InputGroupAddon, InputGroupInput, InputGroupTextarea } from "@/components/ui/input-group"
import { Skeleton } from "@/components/ui/skeleton"
import { useSdkQuery } from "@/lib/graphql/hooks"

function CodeField({ id, label, description, value }: { id: string; label: string; description: string; value: string }) {
  return (
    <Field>
      <FieldLabel htmlFor={id}>{label}</FieldLabel>
      <InputGroup>
        <InputGroupTextarea id={id} readOnly rows={7} value={value} className="font-mono text-xs" />
        <InputGroupAddon align="block-end" className="justify-end">
          <CopyButton value={value} />
        </InputGroupAddon>
      </InputGroup>
      <FieldDescription>{description}</FieldDescription>
    </Field>
  )
}

export function SignupFormTab({ listId }: { listId: string }) {
  const { data, isPending } = useSdkQuery("ListEmbed", { id: listId })
  const embed = data?.list?.embed

  if (isPending || !embed) {
    return (
      <div className="grid gap-6 lg:grid-cols-2">
        <Skeleton className="h-96 rounded-xl" />
        <Skeleton className="h-96 rounded-xl" />
      </div>
    )
  }

  return (
    <div className="grid gap-6 lg:grid-cols-2">
      <Card>
        <CardHeader>
          <CardTitle>Add the form to your site</CardTitle>
          <CardDescription>Share the hosted page or paste one of the snippets into your website.</CardDescription>
        </CardHeader>
        <CardContent>
          <FieldGroup>
            <Field>
              <FieldLabel htmlFor="embed-url">Hosted signup page</FieldLabel>
              <InputGroup>
                <InputGroupInput id="embed-url" readOnly value={embed.subscribeUrl} />
                <InputGroupAddon align="inline-end">
                  <CopyButton value={embed.subscribeUrl} iconOnly variant="ghost" label="Copy URL" />
                </InputGroupAddon>
              </InputGroup>
            </Field>
            <CodeField
              id="embed-html"
              label="HTML form"
              description="Plain HTML you can restyle. Posts directly to Mailer."
              value={embed.htmlForm}
            />
            <CodeField
              id="embed-iframe"
              label="Iframe embed"
              description="Drops in the hosted form as-is."
              value={embed.iframe}
            />
          </FieldGroup>
        </CardContent>
      </Card>
      <Card className="min-h-[32rem]">
        <CardHeader>
          <CardTitle>Live preview</CardTitle>
          <CardDescription>The hosted page your subscribers see.</CardDescription>
          <CardAction>
            <Button
              variant="outline"
              size="sm"
              render={<a href={embed.subscribeUrl} target="_blank" rel="noreferrer" />}
              nativeButton={false}
            >
              <ExternalLinkIcon data-icon="inline-start" />
              Open
            </Button>
          </CardAction>
        </CardHeader>
        <CardContent className="flex flex-1">
          <iframe
            title="Signup form preview"
            src={embed.subscribeUrl}
            className="min-h-[28rem] w-full flex-1 rounded-lg border bg-background"
          />
        </CardContent>
      </Card>
    </div>
  )
}
