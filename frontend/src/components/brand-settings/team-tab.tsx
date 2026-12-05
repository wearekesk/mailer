"use client"

import * as React from "react"
import { zodResolver } from "@hookform/resolvers/zod"
import { ShieldCheckIcon, Trash2Icon, UserPlusIcon, UsersIcon } from "lucide-react"
import { Controller, useForm } from "react-hook-form"
import { z } from "zod"

import { ConfirmDialog } from "@/components/confirm-dialog"
import { CursorPagination, useCursorPagination } from "@/components/data-table/cursor-pagination"
import { columnHelper, DataTable, type DataTableColumn } from "@/components/data-table/data-table"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import {
  Card,
  CardAction,
  CardContent,
  CardDescription,
  CardFooter,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog"
import {
  Empty,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "@/components/ui/empty"
import {
  Field,
  FieldContent,
  FieldDescription,
  FieldError,
  FieldGroup,
  FieldLabel,
} from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Spinner } from "@/components/ui/spinner"
import { Switch } from "@/components/ui/switch"
import type { BrandSettingsFieldsFragment, BrandTeamQuery } from "@/gql/sdk"
import { useSdkMutation, useSdkQuery } from "@/lib/graphql/hooks"
import { toBrandInput } from "./brand-input"

type Member = NonNullable<BrandTeamQuery["brand"]>["team"]["nodes"][number]

const memberSchema = z.object({
  name: z.string(),
  email: z.email("Enter a valid email"),
  password: z.string().min(8, "At least 8 characters"),
})

function AddMemberDialog({ brandId }: { brandId: string }) {
  const [open, setOpen] = React.useState(false)
  const form = useForm<z.infer<typeof memberSchema>>({
    resolver: zodResolver(memberSchema),
    defaultValues: { name: "", email: "", password: "" },
  })
  const create = useSdkMutation("BrandTeamCreate", {
    invalidate: ["BrandTeam"],
    successMessage: "Team member added",
    onSuccess: () => {
      setOpen(false)
      form.reset()
    },
  })
  const onSubmit = form.handleSubmit((v) =>
    create.mutate({ brandId, input: { name: v.name || null, email: v.email, password: v.password } })
  )
  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger render={<Button size="sm" />}>
        <UserPlusIcon data-icon="inline-start" />
        Add member
      </DialogTrigger>
      <DialogContent className="sm:max-w-md">
        <form onSubmit={onSubmit} className="flex flex-col gap-6">
          <DialogHeader>
            <DialogTitle>Add team member</DialogTitle>
            <DialogDescription>
              Members sign in with their own email and can only access this brand.
            </DialogDescription>
          </DialogHeader>
          <FieldGroup>
            <Controller
              name="name"
              control={form.control}
              render={({ field }) => (
                <Field>
                  <FieldLabel htmlFor="member-name">Name</FieldLabel>
                  <Input id="member-name" {...field} />
                </Field>
              )}
            />
            <Controller
              name="email"
              control={form.control}
              render={({ field, fieldState }) => (
                <Field data-invalid={fieldState.invalid}>
                  <FieldLabel htmlFor="member-email">Email</FieldLabel>
                  <Input id="member-email" type="email" aria-invalid={fieldState.invalid} {...field} />
                  <FieldError errors={[fieldState.error]} />
                </Field>
              )}
            />
            <Controller
              name="password"
              control={form.control}
              render={({ field, fieldState }) => (
                <Field data-invalid={fieldState.invalid}>
                  <FieldLabel htmlFor="member-password">Initial password</FieldLabel>
                  <Input
                    id="member-password"
                    type="password"
                    autoComplete="new-password"
                    aria-invalid={fieldState.invalid}
                    {...field}
                  />
                  <FieldDescription>Share it securely; they can change it from their account.</FieldDescription>
                  <FieldError errors={[fieldState.error]} />
                </Field>
              )}
            />
          </FieldGroup>
          <DialogFooter>
            <DialogClose render={<Button variant="outline" type="button" />}>Cancel</DialogClose>
            <Button type="submit" disabled={create.isPending}>
              {create.isPending && <Spinner data-icon="inline-start" />}
              Add member
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}

function RestrictionsCard({ brand }: { brand: BrandSettingsFieldsFragment }) {
  const update = useSdkMutation("BrandSettingsUpdate", {
    invalidate: ["BrandSettings"],
    successMessage: "Permissions updated",
  })
  const r = brand.restrictions
  const options = [
    { key: "campaignsOnly", label: "Campaigns only", description: "Members can create and send campaigns, nothing else." },
    { key: "templatesOnly", label: "Templates only", description: "Members can only manage templates." },
    { key: "listsOnly", label: "Lists only", description: "Members can only manage lists and subscribers." },
  ] as const

  return (
    <Card>
      <CardHeader>
        <CardTitle>Member permissions</CardTitle>
        <CardDescription>Restrict what team members of this brand can access. Off means full access.</CardDescription>
      </CardHeader>
      <CardContent>
        <FieldGroup>
          {options.map((o) => (
            <Field key={o.key} orientation="horizontal" data-disabled={update.isPending || undefined}>
              <FieldContent>
                <FieldLabel htmlFor={`restrict-${o.key}`}>{o.label}</FieldLabel>
                <FieldDescription>{o.description}</FieldDescription>
              </FieldContent>
              <Switch
                id={`restrict-${o.key}`}
                checked={r[o.key]}
                disabled={update.isPending}
                onCheckedChange={(checked) =>
                  update.mutate({
                    id: brand.id,
                    input: toBrandInput(brand, { restrictions: { ...r, [o.key]: checked } }),
                  })
                }
              />
            </Field>
          ))}
        </FieldGroup>
      </CardContent>
    </Card>
  )
}

export function TeamTab({ brand }: { brand: BrandSettingsFieldsFragment }) {
  const pager = useCursorPagination(20)
  const { data, isPending } = useSdkQuery(
    "BrandTeam",
    { id: brand.id, ...pager.variables },
    { placeholderData: (prev) => prev }
  )
  const [toDelete, setToDelete] = React.useState<Member | null>(null)
  const remove = useSdkMutation("BrandTeamDelete", {
    invalidate: ["BrandTeam"],
    successMessage: "Team member removed",
  })
  const team = data?.brand?.team

  const h = columnHelper<Member>()
  const columns = h.columns([
    h.accessor("name", {
      header: "Name",
      cell: ({ row }) => <span className="font-medium">{row.original.name ?? "—"}</span>,
    }),
    h.accessor("email", { header: "Email" }),
    h.accessor("twoFactorEnabled", {
      header: "2FA",
      cell: ({ row }) =>
        row.original.twoFactorEnabled ? (
          <Badge variant="secondary">
            <ShieldCheckIcon />
            Enabled
          </Badge>
        ) : (
          <Badge variant="outline">Off</Badge>
        ),
    }),
    h.display({
      id: "actions",
      header: () => <span className="sr-only">Actions</span>,
      cell: ({ row }) => (
        <div className="flex justify-end">
          <Button
            variant="ghost"
            size="icon-sm"
            aria-label={`Remove ${row.original.email}`}
            onClick={() => setToDelete(row.original)}
          >
            <Trash2Icon />
          </Button>
        </div>
      ),
    }),
  ]) as DataTableColumn<Member>[]

  return (
    <div className="flex flex-col gap-6">
      <Card>
        <CardHeader>
          <CardTitle>Team</CardTitle>
          <CardDescription>People who can sign in to this brand.</CardDescription>
          <CardAction>
            <AddMemberDialog brandId={brand.id} />
          </CardAction>
        </CardHeader>
        <CardContent>
          <DataTable
            columns={columns}
            data={team?.nodes ?? []}
            getRowId={(m) => m.id}
            loading={isPending}
            empty={
              <Empty>
                <EmptyHeader>
                  <EmptyMedia variant="icon">
                    <UsersIcon />
                  </EmptyMedia>
                  <EmptyTitle>No team members</EmptyTitle>
                  <EmptyDescription>Invite colleagues or clients to work on this brand.</EmptyDescription>
                </EmptyHeader>
              </Empty>
            }
          />
        </CardContent>
        {team && team.totalCount > pager.pageSize && (
          <CardFooter>
            <CursorPagination
              pageInfo={team.pageInfo}
              totalCount={team.totalCount}
              page={pager.page}
              pageSize={pager.pageSize}
              onNext={() => pager.next(team.pageInfo)}
              onPrevious={() => pager.previous(team.pageInfo)}
            />
          </CardFooter>
        )}
      </Card>
      <RestrictionsCard brand={brand} />
      <ConfirmDialog
        open={toDelete !== null}
        onOpenChange={(open) => !open && setToDelete(null)}
        title={`Remove ${toDelete?.email ?? "member"}?`}
        description="They will be signed out and lose access to this brand immediately."
        confirmLabel="Remove member"
        onConfirm={async () => {
          if (toDelete) await remove.mutateAsync({ id: toDelete.id })
        }}
      />
    </div>
  )
}
