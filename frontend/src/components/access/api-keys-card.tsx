"use client"

import * as React from "react"
import { CalendarIcon, KeyRoundIcon, PencilIcon, PlusIcon, ShieldOffIcon, TriangleAlertIcon, XIcon } from "lucide-react"

import { ConfirmDialog } from "@/components/confirm-dialog"
import { CopyButton } from "@/components/copy-button"
import { CursorPagination, useCursorPagination } from "@/components/data-table/cursor-pagination"
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Calendar } from "@/components/ui/calendar"
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"
import { Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle } from "@/components/ui/empty"
import { Field, FieldDescription, FieldError, FieldGroup, FieldLabel, FieldLegend, FieldSet } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { InputGroup, InputGroupAddon, InputGroupInput } from "@/components/ui/input-group"
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover"
import { Skeleton } from "@/components/ui/skeleton"
import { Spinner } from "@/components/ui/spinner"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip"
import type { ApiKeyFieldsFragment } from "@/gql/sdk"
import { formatDate, formatRelative } from "@/lib/format"
import { GraphQLRequestError } from "@/lib/graphql/errors"
import { useSdkMutation, useSdkQuery } from "@/lib/graphql/hooks"
import { BrandAccessField } from "./brand-access-field"
import { ScopeMatrix } from "./scope-matrix"
import { summarizeScopes, type Scope } from "./scopes"

const PAGE_SIZE = 20

interface KeyDraft {
  name: string
  brandIds: string[] | null
  scopes: Scope[]
  expiresAt: Date | null
}

function KeyStatus({ apiKey }: { apiKey: ApiKeyFieldsFragment }) {
  if (apiKey.revokedAt) return <Badge variant="destructive">Revoked</Badge>
  if (!apiKey.active) return <Badge variant="outline">Expired</Badge>
  return <Badge variant="secondary">Active</Badge>
}

function ApiKeyDialog({
  open,
  onOpenChange,
  editing,
}: {
  open: boolean
  onOpenChange: (open: boolean) => void
  editing: ApiKeyFieldsFragment | null
}) {
  const [draft, setDraft] = React.useState<KeyDraft>(() => ({
    name: editing?.name ?? "",
    brandIds: editing ? (editing.brandIds ?? null) : null,
    scopes: (editing?.scopes as Scope[] | undefined) ?? [],
    expiresAt: editing?.expiresAt ? new Date(editing.expiresAt) : null,
  }))
  const [created, setCreated] = React.useState<string | null>(null)
  const [fieldErrors, setFieldErrors] = React.useState<Record<string, string>>({})

  const onError = (error: Error) => setFieldErrors(error instanceof GraphQLRequestError ? error.fieldErrors : {})
  const create = useSdkMutation("AccessCreateApiKey", {
    invalidate: ["AccessApiKeys"],
    onSuccess: (res) => setCreated(res.createApiKey.key),
    onError,
  })
  const update = useSdkMutation("AccessUpdateApiKey", {
    invalidate: ["AccessApiKeys"],
    successMessage: "API key updated",
    onSuccess: () => onOpenChange(false),
    onError,
  })
  const pending = create.isPending || update.isPending

  function submit(event: React.FormEvent) {
    event.preventDefault()
    const errors: Record<string, string> = {}
    if (!draft.name.trim()) errors.name = "Give the key a name."
    if (!draft.scopes.length) errors.scopes = "Pick at least one permission."
    if (draft.brandIds && !draft.brandIds.length) errors.brandIds = "Pick at least one brand."
    setFieldErrors(errors)
    if (Object.keys(errors).length) return
    const input = {
      name: draft.name.trim(),
      brandIds: draft.brandIds,
      scopes: draft.scopes,
      expiresAt: draft.expiresAt ? draft.expiresAt.toISOString() : null,
    }
    if (editing) update.mutate({ id: editing.id, input })
    else create.mutate({ input })
  }

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-h-[90svh] overflow-y-auto sm:max-w-2xl">
        {created ? (
          <>
            <DialogHeader>
              <DialogTitle>API key created</DialogTitle>
              <DialogDescription>
                Send it as the <code className="font-mono">X-Api-Key</code> header to <code className="font-mono">/graphql</code>{" "}
                or the MCP endpoint.
              </DialogDescription>
            </DialogHeader>
            <Alert>
              <TriangleAlertIcon />
              <AlertTitle>Copy it now</AlertTitle>
              <AlertDescription>This key won&apos;t be shown again. Store it somewhere safe.</AlertDescription>
            </Alert>
            <InputGroup>
              <InputGroupInput readOnly value={created} className="font-mono" aria-label="New API key" />
              <InputGroupAddon align="inline-end">
                <CopyButton value={created} iconOnly variant="ghost" label="Copy API key" />
              </InputGroupAddon>
            </InputGroup>
            <DialogFooter>
              <DialogClose render={<Button />}>Done</DialogClose>
            </DialogFooter>
          </>
        ) : (
          <form onSubmit={submit} className="flex flex-col gap-6">
            <DialogHeader>
              <DialogTitle>{editing ? `Edit “${editing.name}”` : "Create API key"}</DialogTitle>
              <DialogDescription>
                Keys act with exactly these permissions, on these brands. You can&apos;t grant more than you have.
              </DialogDescription>
            </DialogHeader>
            <FieldGroup>
              <Field data-invalid={!!fieldErrors.name || undefined}>
                <FieldLabel htmlFor="key-name">Name</FieldLabel>
                <Input
                  id="key-name"
                  placeholder="Zapier integration"
                  value={draft.name}
                  aria-invalid={!!fieldErrors.name || undefined}
                  onChange={(e) => setDraft((d) => ({ ...d, name: e.target.value }))}
                />
                <FieldError>{fieldErrors.name}</FieldError>
              </Field>
              <BrandAccessField
                idPrefix="key-brands"
                value={draft.brandIds}
                onChange={(brandIds) => setDraft((d) => ({ ...d, brandIds }))}
                error={fieldErrors.brandIds}
              />
              <FieldSet>
                <FieldLegend variant="label">Permissions</FieldLegend>
                <ScopeMatrix
                  idPrefix="key-scope"
                  value={draft.scopes}
                  onChange={(scopes) => setDraft((d) => ({ ...d, scopes }))}
                />
                {fieldErrors.scopes && <FieldError>{fieldErrors.scopes}</FieldError>}
              </FieldSet>
              <Field>
                <FieldLabel htmlFor="key-expiry">Expires</FieldLabel>
                <div className="flex items-center gap-2">
                  <Popover>
                    <PopoverTrigger render={<Button id="key-expiry" type="button" variant="outline" />}>
                      <CalendarIcon data-icon="inline-start" />
                      {draft.expiresAt ? formatDate(draft.expiresAt.toISOString()) : "Never"}
                    </PopoverTrigger>
                    <PopoverContent className="w-auto p-0" align="start">
                      <Calendar
                        mode="single"
                        selected={draft.expiresAt ?? undefined}
                        disabled={{ before: new Date() }}
                        onSelect={(date) => setDraft((d) => ({ ...d, expiresAt: date ?? null }))}
                      />
                    </PopoverContent>
                  </Popover>
                  {draft.expiresAt && (
                    <Button
                      type="button"
                      variant="ghost"
                      size="icon-sm"
                      aria-label="Never expire"
                      onClick={() => setDraft((d) => ({ ...d, expiresAt: null }))}
                    >
                      <XIcon />
                    </Button>
                  )}
                </div>
                <FieldDescription>Optional. The key stops working at the start of that day (UTC).</FieldDescription>
              </Field>
            </FieldGroup>
            <DialogFooter>
              <DialogClose render={<Button type="button" variant="outline" />}>Cancel</DialogClose>
              <Button type="submit" disabled={pending}>
                {pending && <Spinner data-icon="inline-start" />}
                {editing ? "Save changes" : "Create key"}
              </Button>
            </DialogFooter>
          </form>
        )}
      </DialogContent>
    </Dialog>
  )
}

export function ApiKeysCard() {
  const pagination = useCursorPagination(PAGE_SIZE)
  const { data, isPending } = useSdkQuery("AccessApiKeys", pagination.variables)
  const connection = data?.me?.apiKeys
  const keys = connection?.nodes ?? []
  const [dialog, setDialog] = React.useState<{ editing: ApiKeyFieldsFragment | null; key: number } | null>(null)
  const [revoking, setRevoking] = React.useState<ApiKeyFieldsFragment | null>(null)
  const revoke = useSdkMutation("AccessRevokeApiKey", { invalidate: ["AccessApiKeys"], successMessage: "API key revoked" })

  return (
    <Card>
      <CardHeader>
        <CardTitle>API keys</CardTitle>
        <CardDescription>
          Scoped keys for GraphQL and MCP clients, sent as the <code className="font-mono">X-Api-Key</code> header.
        </CardDescription>
        <CardAction>
          <Button onClick={() => setDialog({ editing: null, key: Date.now() })}>
            <PlusIcon data-icon="inline-start" />
            Create key
          </Button>
        </CardAction>
      </CardHeader>
      <CardContent className="flex flex-col gap-4">
        {isPending ? (
          <Skeleton className="h-32 w-full" />
        ) : keys.length === 0 ? (
          <Empty className="border">
            <EmptyHeader>
              <EmptyMedia variant="icon">
                <KeyRoundIcon />
              </EmptyMedia>
              <EmptyTitle>No API keys</EmptyTitle>
              <EmptyDescription>Create a key for each integration so you can revoke them one by one.</EmptyDescription>
            </EmptyHeader>
          </Empty>
        ) : (
          <div className="overflow-x-auto rounded-lg border">
            <Table>
              <TableHeader className="bg-muted/50">
                <TableRow>
                  <TableHead>Name</TableHead>
                  <TableHead>Brands</TableHead>
                  <TableHead>Permissions</TableHead>
                  <TableHead>Last used</TableHead>
                  <TableHead>Expires</TableHead>
                  <TableHead>Status</TableHead>
                  <TableHead>
                    <span className="sr-only">Actions</span>
                  </TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {keys.map((k) => (
                  <TableRow key={k.id}>
                    <TableCell>
                      <div className="flex flex-col">
                        <span className="font-medium">{k.name}</span>
                        <code className="text-xs text-muted-foreground">{k.prefix}…</code>
                      </div>
                    </TableCell>
                    <TableCell className="max-w-48 truncate">
                      {k.brands === null || k.brandIds === null ? "All brands" : k.brands.map((b) => b.name).join(", ")}
                    </TableCell>
                    <TableCell className="max-w-64">
                      <Tooltip>
                        <TooltipTrigger render={<span className="line-clamp-1 cursor-default" />}>
                          {summarizeScopes(k.scopes as Scope[])}
                        </TooltipTrigger>
                        <TooltipContent className="max-w-80">{summarizeScopes(k.scopes as Scope[])}</TooltipContent>
                      </Tooltip>
                    </TableCell>
                    <TableCell className="text-muted-foreground">{k.lastUsedAt ? formatRelative(k.lastUsedAt) : "Never"}</TableCell>
                    <TableCell className="text-muted-foreground">{k.expiresAt ? formatDate(k.expiresAt) : "Never"}</TableCell>
                    <TableCell>
                      <KeyStatus apiKey={k} />
                    </TableCell>
                    <TableCell className="text-right">
                      {!k.revokedAt && (
                        <div className="flex justify-end gap-1">
                          <Button
                            variant="ghost"
                            size="icon-sm"
                            aria-label={`Edit ${k.name}`}
                            onClick={() => setDialog({ editing: k, key: Date.now() })}
                          >
                            <PencilIcon />
                          </Button>
                          <Button variant="ghost" size="icon-sm" aria-label={`Revoke ${k.name}`} onClick={() => setRevoking(k)}>
                            <ShieldOffIcon />
                          </Button>
                        </div>
                      )}
                    </TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          </div>
        )}
        {connection && connection.totalCount > PAGE_SIZE && (
          <CursorPagination
            pageInfo={connection.pageInfo}
            totalCount={connection.totalCount}
            page={pagination.page}
            pageSize={PAGE_SIZE}
            onNext={() => pagination.next(connection.pageInfo)}
            onPrevious={() => pagination.previous(connection.pageInfo)}
          />
        )}
      </CardContent>
      {dialog && (
        <ApiKeyDialog
          key={dialog.key}
          open
          editing={dialog.editing}
          onOpenChange={(open) => !open && setDialog(null)}
        />
      )}
      <ConfirmDialog
        open={revoking !== null}
        onOpenChange={(open) => !open && setRevoking(null)}
        title={`Revoke “${revoking?.name ?? ""}”?`}
        description="Requests using this key will fail immediately. This can't be undone."
        confirmLabel="Revoke key"
        onConfirm={async () => {
          if (revoking) await revoke.mutateAsync({ id: revoking.id })
        }}
      />
    </Card>
  )
}
