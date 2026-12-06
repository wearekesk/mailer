"use client"

import * as React from "react"
import { PencilIcon, ShieldCheckIcon, Trash2Icon, UserPlusIcon, UsersIcon } from "lucide-react"

import { ConfirmDialog } from "@/components/confirm-dialog"
import { CursorPagination, useCursorPagination } from "@/components/data-table/cursor-pagination"
import { useAccess } from "@/components/shell/me-context"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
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
import { Field, FieldError, FieldGroup, FieldLabel, FieldLegend, FieldSet } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Skeleton } from "@/components/ui/skeleton"
import { Spinner } from "@/components/ui/spinner"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import type { TeamMemberFieldsFragment } from "@/gql/sdk"
import { GraphQLRequestError } from "@/lib/graphql/errors"
import { useSdkMutation, useSdkQuery } from "@/lib/graphql/hooks"
import { BrandAccessField } from "./brand-access-field"
import { ScopeMatrix } from "./scope-matrix"
import { summarizeScopes, type Scope } from "./scopes"

const PAGE_SIZE = 20
const EMAIL_RE = /^[^\s@]+@[^\s@]+\.[^\s@]+$/

function MemberDialog({
  open,
  onOpenChange,
  editing,
}: {
  open: boolean
  onOpenChange: (open: boolean) => void
  editing: TeamMemberFieldsFragment | null
}) {
  const [name, setName] = React.useState(editing?.name ?? "")
  const [email, setEmail] = React.useState(editing?.email ?? "")
  const [password, setPassword] = React.useState("")
  const [brandIds, setBrandIds] = React.useState<string[] | null>(editing ? (editing.brandIds ?? null) : null)
  const [scopes, setScopes] = React.useState<Scope[]>((editing?.scopes as Scope[] | undefined) ?? [])
  const [errors, setErrors] = React.useState<Record<string, string>>({})

  const onError = (error: Error) => setErrors(error instanceof GraphQLRequestError ? error.fieldErrors : {})
  const done = { invalidate: ["AccessTeamMembers" as const, "BrandTeam" as const], onSuccess: () => onOpenChange(false), onError }
  const create = useSdkMutation("AccessCreateTeamMember", { ...done, successMessage: "Team member added" })
  const update = useSdkMutation("AccessUpdateTeamMember", { ...done, successMessage: "Team member updated" })
  const pending = create.isPending || update.isPending

  function submit(event: React.FormEvent) {
    event.preventDefault()
    const next: Record<string, string> = {}
    if (!editing && !EMAIL_RE.test(email.trim())) next.email = "Enter a valid email."
    if (!editing && password.length < 10) next.password = "At least 10 characters."
    if (!scopes.length) next.scopes = "Pick at least one permission."
    if (brandIds && !brandIds.length) next.brandIds = "Pick at least one brand."
    setErrors(next)
    if (Object.keys(next).length) return
    if (editing) {
      update.mutate({ id: editing.id, input: { name: name.trim() || null, brandIds, scopes } })
    } else {
      create.mutate({ input: { name: name.trim() || null, email: email.trim(), password, brandIds, scopes } })
    }
  }

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-h-[90svh] overflow-y-auto sm:max-w-2xl">
        <form onSubmit={submit} className="flex flex-col gap-6">
          <DialogHeader>
            <DialogTitle>{editing ? `Edit ${editing.name || editing.email}` : "Add team member"}</DialogTitle>
            <DialogDescription>Choose which brands they can open and what they can do there.</DialogDescription>
          </DialogHeader>
          <FieldGroup>
            <div className="grid gap-4 md:grid-cols-2">
              <Field>
                <FieldLabel htmlFor="member-name">Name</FieldLabel>
                <Input id="member-name" value={name} onChange={(e) => setName(e.target.value)} />
              </Field>
              <Field data-invalid={!!errors.email || undefined} data-disabled={!!editing || undefined}>
                <FieldLabel htmlFor="member-email">Email</FieldLabel>
                <Input
                  id="member-email"
                  type="email"
                  value={email}
                  disabled={!!editing}
                  aria-invalid={!!errors.email || undefined}
                  onChange={(e) => setEmail(e.target.value)}
                />
                <FieldError>{errors.email}</FieldError>
              </Field>
            </div>
            {!editing && (
              <Field data-invalid={!!errors.password || undefined}>
                <FieldLabel htmlFor="member-password">Temporary password</FieldLabel>
                <Input
                  id="member-password"
                  type="password"
                  autoComplete="new-password"
                  value={password}
                  aria-invalid={!!errors.password || undefined}
                  onChange={(e) => setPassword(e.target.value)}
                />
                <FieldError>{errors.password}</FieldError>
              </Field>
            )}
            <BrandAccessField idPrefix="member-brands" value={brandIds} onChange={setBrandIds} error={errors.brandIds} />
            <FieldSet>
              <FieldLegend variant="label">Permissions</FieldLegend>
              <ScopeMatrix idPrefix="member-scope" value={scopes} onChange={setScopes} />
              {errors.scopes && <FieldError>{errors.scopes}</FieldError>}
            </FieldSet>
          </FieldGroup>
          <DialogFooter>
            <DialogClose render={<Button type="button" variant="outline" />}>Cancel</DialogClose>
            <Button type="submit" disabled={pending}>
              {pending && <Spinner data-icon="inline-start" />}
              {editing ? "Save changes" : "Add member"}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}

/** Account-wide team: members, their brands and permissions. */
export function TeamCard() {
  const access = useAccess()
  const canWrite = access.can("TEAM_WRITE")
  const pagination = useCursorPagination(PAGE_SIZE)
  const { data, isPending } = useSdkQuery("AccessTeamMembers", pagination.variables)
  const connection = data?.me?.teamMembers
  const members = connection?.nodes ?? []
  const [dialog, setDialog] = React.useState<{ editing: TeamMemberFieldsFragment | null; key: number } | null>(null)
  const [deleting, setDeleting] = React.useState<TeamMemberFieldsFragment | null>(null)
  const remove = useSdkMutation("AccessDeleteTeamMember", {
    invalidate: ["AccessTeamMembers", "BrandTeam"],
    successMessage: "Team member removed",
  })

  return (
    <Card>
      <CardHeader>
        <CardTitle>Team</CardTitle>
        <CardDescription>People who can sign in to this account, the brands they can open and what they can do.</CardDescription>
        {canWrite && (
          <CardAction>
            <Button onClick={() => setDialog({ editing: null, key: Date.now() })}>
              <UserPlusIcon data-icon="inline-start" />
              Add member
            </Button>
          </CardAction>
        )}
      </CardHeader>
      <CardContent className="flex flex-col gap-4">
        {isPending ? (
          <Skeleton className="h-32 w-full" />
        ) : members.length === 0 ? (
          <Empty className="border">
            <EmptyHeader>
              <EmptyMedia variant="icon">
                <UsersIcon />
              </EmptyMedia>
              <EmptyTitle>No team members yet</EmptyTitle>
              <EmptyDescription>Invite colleagues with only the access they need.</EmptyDescription>
            </EmptyHeader>
          </Empty>
        ) : (
          <div className="overflow-x-auto rounded-lg border">
            <Table>
              <TableHeader className="bg-muted/50">
                <TableRow>
                  <TableHead>Member</TableHead>
                  <TableHead>Brands</TableHead>
                  <TableHead>Permissions</TableHead>
                  <TableHead>2FA</TableHead>
                  {canWrite && (
                    <TableHead>
                      <span className="sr-only">Actions</span>
                    </TableHead>
                  )}
                </TableRow>
              </TableHeader>
              <TableBody>
                {members.map((m) => (
                  <TableRow key={m.id}>
                    <TableCell>
                      <div className="flex flex-col">
                        <span className="font-medium">{m.name || m.email}</span>
                        {m.name && <span className="text-xs text-muted-foreground">{m.email}</span>}
                      </div>
                    </TableCell>
                    <TableCell className="max-w-48 truncate">
                      {m.brandIds === null || m.brands === null ? "All brands" : m.brands.map((b) => b.name).join(", ")}
                    </TableCell>
                    <TableCell className="max-w-72">
                      <span className="line-clamp-2">{summarizeScopes(m.scopes as Scope[])}</span>
                    </TableCell>
                    <TableCell>
                      {m.twoFactorEnabled ? (
                        <Badge variant="secondary">
                          <ShieldCheckIcon />
                          On
                        </Badge>
                      ) : (
                        <Badge variant="outline">Off</Badge>
                      )}
                    </TableCell>
                    {canWrite && (
                      <TableCell className="text-right">
                        <div className="flex justify-end gap-1">
                          <Button
                            variant="ghost"
                            size="icon-sm"
                            aria-label={`Edit ${m.email}`}
                            onClick={() => setDialog({ editing: m, key: Date.now() })}
                          >
                            <PencilIcon />
                          </Button>
                          <Button variant="ghost" size="icon-sm" aria-label={`Remove ${m.email}`} onClick={() => setDeleting(m)}>
                            <Trash2Icon />
                          </Button>
                        </div>
                      </TableCell>
                    )}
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
        <MemberDialog key={dialog.key} open editing={dialog.editing} onOpenChange={(open) => !open && setDialog(null)} />
      )}
      <ConfirmDialog
        open={deleting !== null}
        onOpenChange={(open) => !open && setDeleting(null)}
        title={`Remove ${deleting?.name || deleting?.email || ""}?`}
        description="They lose access immediately and their sessions end."
        confirmLabel="Remove member"
        onConfirm={async () => {
          if (deleting) await remove.mutateAsync({ id: deleting.id })
        }}
      />
    </Card>
  )
}
