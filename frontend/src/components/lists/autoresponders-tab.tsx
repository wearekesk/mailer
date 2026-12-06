"use client"

import * as React from "react"
import Link from "next/link"
import { useRouter } from "next/navigation"
import {
  CalendarClockIcon,
  CopyIcon,
  EllipsisIcon,
  EyeIcon,
  MailIcon,
  PencilIcon,
  PlusIcon,
  Trash2Icon,
  WorkflowIcon,
  ZapIcon,
} from "lucide-react"

import { ConfirmDialog } from "@/components/confirm-dialog"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardAction, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "@/components/ui/card"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu"
import { Empty, EmptyContent, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle } from "@/components/ui/empty"
import { Field, FieldDescription, FieldError, FieldGroup, FieldLabel } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Item, ItemActions, ItemContent, ItemDescription, ItemGroup, ItemMedia, ItemTitle } from "@/components/ui/item"
import { Select, SelectContent, SelectGroup, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select"
import { Skeleton } from "@/components/ui/skeleton"
import { Spinner } from "@/components/ui/spinner"
import { Switch } from "@/components/ui/switch"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import type {
  AutorespondersForListQuery,
  SchemaAutoresponderType,
  SchemaCustomFieldType,
  SchemaDelayUnit,
} from "@/gql/sdk"
import { formatNumber } from "@/lib/format"
import { useSdkMutation, useSdkQuery } from "@/lib/graphql/hooks"
import { MergeTagInput, PERSONALIZE_HINT, useMergeTagOptions } from "@/components/email-editor/merge-tag-picker"
import { brandHref } from "@/lib/routes"
import { AUTORESPONDER_TYPE_LABEL, DELAY_UNITS, delayLabel } from "./autoresponder-utils"

type Autoresponder = NonNullable<AutorespondersForListQuery["list"]>["autoresponders"]["nodes"][number]
type Email = Autoresponder["emails"]["nodes"][number]

function editorHref(brandId: string, listId: string, emailId: string) {
  return brandHref(brandId, `lists/${encodeURIComponent(listId)}/autoresponders/${encodeURIComponent(emailId)}`)
}

function CreateAutoresponderDialog({
  listId,
  dateFields,
  open,
  onOpenChange,
}: {
  listId: string
  dateFields: string[]
  open: boolean
  onOpenChange: (open: boolean) => void
}) {
  const [name, setName] = React.useState("")
  const [type, setType] = React.useState<SchemaAutoresponderType>("SIGNUP")
  const [field, setField] = React.useState<string | null>(null)
  const create = useSdkMutation("AutorespondersCreate", {
    invalidate: ["AutorespondersForList"],
    successMessage: "Autoresponder created",
    onSuccess: () => {
      setName("")
      onOpenChange(false)
    },
  })
  const fieldItems = [{ label: "Choose a date field", value: null as string | null }, ...dateFields.map((f) => ({ label: f, value: f as string | null }))]
  const needsField = type === "CUSTOM_FIELD_DATE"
  const valid = name.trim() && (!needsField || field)

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="sm:max-w-md">
        <form
          className="flex flex-col gap-6"
          onSubmit={(e) => {
            e.preventDefault()
            if (valid)
              create.mutate({
                input: { listId, name: name.trim(), type, customField: needsField ? field : null },
              })
          }}
        >
          <DialogHeader>
            <DialogTitle>New autoresponder</DialogTitle>
            <DialogDescription>A sequence of emails sent automatically to each subscriber.</DialogDescription>
          </DialogHeader>
          <FieldGroup>
            <Field>
              <FieldLabel htmlFor="ar-name">Name</FieldLabel>
              <Input id="ar-name" autoFocus placeholder="Welcome series" value={name} onChange={(e) => setName(e.target.value)} />
            </Field>
            <Field>
              <FieldLabel id="ar-type-label">Starts</FieldLabel>
              <ToggleGroup
                aria-labelledby="ar-type-label"
                variant="outline"
                value={[type]}
                onValueChange={(v) => v[0] && setType(v[0] as SchemaAutoresponderType)}
              >
                <ToggleGroupItem value="SIGNUP">
                  <ZapIcon />
                  On signup
                </ToggleGroupItem>
                <ToggleGroupItem value="CUSTOM_FIELD_DATE" disabled={dateFields.length === 0}>
                  <CalendarClockIcon />
                  On a date
                </ToggleGroupItem>
              </ToggleGroup>
              {dateFields.length === 0 && (
                <FieldDescription>Add a Date custom field to send on birthdays or renewals.</FieldDescription>
              )}
            </Field>
            {needsField && (
              <Field data-invalid={!field || undefined}>
                <FieldLabel htmlFor="ar-field">Date field</FieldLabel>
                <Select items={fieldItems} value={field} onValueChange={(v) => setField(v as string | null)}>
                  <SelectTrigger id="ar-field" className="w-full">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectGroup>
                      {fieldItems.map((i) => (
                        <SelectItem key={i.value ?? "none"} value={i.value}>
                          {i.label}
                        </SelectItem>
                      ))}
                    </SelectGroup>
                  </SelectContent>
                </Select>
                {!field && <FieldError>Pick the field that holds the date.</FieldError>}
              </Field>
            )}
          </FieldGroup>
          <DialogFooter>
            <Button type="button" variant="outline" onClick={() => onOpenChange(false)}>
              Cancel
            </Button>
            <Button type="submit" disabled={!valid || create.isPending}>
              {create.isPending && <Spinner data-icon="inline-start" />}
              Create
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}

function AddEmailDialog({
  brandId,
  listId,
  autoresponder,
  onOpenChange,
}: {
  brandId: string
  listId: string
  autoresponder: Autoresponder | null
  onOpenChange: (open: boolean) => void
}) {
  const router = useRouter()
  const [subject, setSubject] = React.useState("")
  const tags = useMergeTagOptions(brandId, listId)
  const [amount, setAmount] = React.useState("1")
  const [unit, setUnit] = React.useState<SchemaDelayUnit>("DAYS")
  const [fromName, setFromName] = React.useState("")
  const [fromEmail, setFromEmail] = React.useState("")
  const create = useSdkMutation("AutorespondersCreateEmail", {
    invalidate: ["AutorespondersForList"],
    successMessage: "Email added — design it now",
    onSuccess: (d) => {
      onOpenChange(false)
      router.push(editorHref(brandId, listId, d.createAutoresponderEmail.id))
    },
  })
  const unitItems = DELAY_UNITS.map((u) => ({ label: u.label, value: u.value }))
  const delay = Math.max(0, Number.parseInt(amount, 10) || 0)

  return (
    <Dialog open={!!autoresponder} onOpenChange={onOpenChange}>
      <DialogContent className="sm:max-w-md">
        <form
          className="flex flex-col gap-6"
          onSubmit={(e) => {
            e.preventDefault()
            if (!autoresponder || !subject.trim()) return
            create.mutate({
              autoresponderId: autoresponder.id,
              input: {
                subject: subject.trim(),
                delayAmount: delay,
                delayUnit: unit,
                fromName: fromName.trim() || null,
                fromEmail: fromEmail.trim() || null,
                trackOpens: true,
                trackClicks: true,
              },
            })
          }}
        >
          <DialogHeader>
            <DialogTitle>Add email to “{autoresponder?.name}”</DialogTitle>
            <DialogDescription>Set the subject and timing; you&apos;ll design the content next.</DialogDescription>
          </DialogHeader>
          <FieldGroup>
            <Field>
              <FieldLabel htmlFor="are-subject">Subject</FieldLabel>
              <MergeTagInput id="are-subject" autoFocus value={subject} onValueChange={setSubject} tags={tags} />
              <FieldDescription>{PERSONALIZE_HINT}</FieldDescription>
            </Field>
            <Field>
              <FieldLabel htmlFor="are-delay">Send</FieldLabel>
              <div className="flex gap-2">
                <Input
                  id="are-delay"
                  type="number"
                  min={0}
                  className="w-24"
                  value={amount}
                  onChange={(e) => setAmount(e.target.value)}
                />
                <Select items={unitItems} value={unit} onValueChange={(v) => v && setUnit(v as SchemaDelayUnit)}>
                  <SelectTrigger className="flex-1" aria-label="Delay unit">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectGroup>
                      {unitItems.map((i) => (
                        <SelectItem key={i.value} value={i.value}>
                          {i.label}
                        </SelectItem>
                      ))}
                    </SelectGroup>
                  </SelectContent>
                </Select>
              </div>
              <FieldDescription>{delayLabel(delay, unit, autoresponder?.type)}. Use 0 to send right away.</FieldDescription>
            </Field>
            <div className="grid gap-4 sm:grid-cols-2">
              <Field>
                <FieldLabel htmlFor="are-from-name">From name</FieldLabel>
                <Input id="are-from-name" placeholder="Brand default" value={fromName} onChange={(e) => setFromName(e.target.value)} />
              </Field>
              <Field>
                <FieldLabel htmlFor="are-from-email">From email</FieldLabel>
                <Input
                  id="are-from-email"
                  type="email"
                  placeholder="Brand default"
                  value={fromEmail}
                  onChange={(e) => setFromEmail(e.target.value)}
                />
              </Field>
            </div>
          </FieldGroup>
          <DialogFooter>
            <Button type="button" variant="outline" onClick={() => onOpenChange(false)}>
              Cancel
            </Button>
            <Button type="submit" disabled={!subject.trim() || create.isPending}>
              {create.isPending && <Spinner data-icon="inline-start" />}
              Create & design
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}

function EmailStep({
  brandId,
  listId,
  email,
  type,
  index,
}: {
  brandId: string
  listId: string
  email: Email
  type: SchemaAutoresponderType
  index: number
}) {
  const [confirmDelete, setConfirmDelete] = React.useState(false)
  const toggle = useSdkMutation("AutorespondersSetEmailEnabled", {
    invalidate: ["AutorespondersForList"],
    successMessage: (d) => (d.setAutoresponderEmailEnabled.enabled ? "Email enabled" : "Email paused"),
  })
  const duplicate = useSdkMutation("AutorespondersDuplicateEmail", {
    invalidate: ["AutorespondersForList"],
    successMessage: "Email duplicated",
  })
  const remove = useSdkMutation("AutorespondersDeleteEmail", {
    invalidate: ["AutorespondersForList"],
    successMessage: "Email deleted",
  })

  return (
    <Item variant="outline">
      <ItemMedia variant="icon">
        <span className="text-xs font-semibold tabular-nums">{index + 1}</span>
      </ItemMedia>
      <ItemContent>
        <ItemTitle className="flex-wrap">
          <Link href={editorHref(brandId, listId, email.id)} className="hover:underline">
            {email.subject || "Untitled email"}
          </Link>
          {!email.enabled && <Badge variant="outline">Paused</Badge>}
        </ItemTitle>
        <ItemDescription>
          {delayLabel(email.delayAmount, email.delayUnit, type)} · {formatNumber(email.recipients)} sent
        </ItemDescription>
      </ItemContent>
      <ItemActions>
        <Switch
          checked={email.enabled}
          disabled={toggle.isPending}
          onCheckedChange={(enabled) => toggle.mutate({ id: email.id, enabled })}
          aria-label={email.enabled ? "Pause email" : "Enable email"}
        />
        <DropdownMenu>
          <DropdownMenuTrigger render={<Button variant="ghost" size="icon-sm" aria-label="Email actions" />}>
            <EllipsisIcon />
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end" className="min-w-44">
            <DropdownMenuGroup>
              <DropdownMenuItem render={<Link href={editorHref(brandId, listId, email.id)} />}>
                <PencilIcon />
                Edit
              </DropdownMenuItem>
              <DropdownMenuItem render={<a href={email.previewUrl} target="_blank" rel="noreferrer" />}>
                <EyeIcon />
                Preview
              </DropdownMenuItem>
              <DropdownMenuItem onClick={() => duplicate.mutate({ id: email.id })}>
                <CopyIcon />
                Duplicate
              </DropdownMenuItem>
            </DropdownMenuGroup>
            <DropdownMenuSeparator />
            <DropdownMenuGroup>
              <DropdownMenuItem variant="destructive" onClick={() => setConfirmDelete(true)}>
                <Trash2Icon />
                Delete
              </DropdownMenuItem>
            </DropdownMenuGroup>
          </DropdownMenuContent>
        </DropdownMenu>
      </ItemActions>
      <ConfirmDialog
        open={confirmDelete}
        onOpenChange={setConfirmDelete}
        title="Delete this email?"
        description={`“${email.subject}” is removed from the sequence. Already-sent copies are unaffected.`}
        onConfirm={() => remove.mutateAsync({ id: email.id })}
      />
    </Item>
  )
}

function AutoresponderCard({
  brandId,
  listId,
  autoresponder,
  onAddEmail,
}: {
  brandId: string
  listId: string
  autoresponder: Autoresponder
  onAddEmail: () => void
}) {
  const [confirmDelete, setConfirmDelete] = React.useState(false)
  const remove = useSdkMutation("AutorespondersDelete", {
    invalidate: ["AutorespondersForList"],
    successMessage: "Autoresponder deleted",
  })
  const emails = autoresponder.emails.nodes

  return (
    <Card>
      <CardHeader>
        <CardTitle className="flex items-center gap-2">
          <WorkflowIcon />
          <span className="truncate">{autoresponder.name}</span>
        </CardTitle>
        <CardDescription>
          {AUTORESPONDER_TYPE_LABEL[autoresponder.type]}
          {autoresponder.customField && ` · ${autoresponder.customField}`} · {emails.length} email
          {emails.length === 1 ? "" : "s"}
        </CardDescription>
        <CardAction>
          <Button
            variant="ghost"
            size="icon-sm"
            aria-label={`Delete ${autoresponder.name}`}
            onClick={() => setConfirmDelete(true)}
          >
            <Trash2Icon />
          </Button>
        </CardAction>
      </CardHeader>
      <CardContent>
        {emails.length === 0 ? (
          <Empty className="border border-dashed">
            <EmptyHeader>
              <EmptyMedia variant="icon">
                <MailIcon />
              </EmptyMedia>
              <EmptyTitle>No emails in this sequence</EmptyTitle>
              <EmptyDescription>Add the first email to start sending.</EmptyDescription>
            </EmptyHeader>
          </Empty>
        ) : (
          <ItemGroup className="gap-2">
            {emails.map((email, index) => (
              <EmailStep
                key={email.id}
                brandId={brandId}
                listId={listId}
                email={email}
                type={autoresponder.type}
                index={index}
              />
            ))}
          </ItemGroup>
        )}
      </CardContent>
      <CardFooter>
        <Button variant="outline" onClick={onAddEmail}>
          <PlusIcon data-icon="inline-start" />
          Add email
        </Button>
      </CardFooter>
      <ConfirmDialog
        open={confirmDelete}
        onOpenChange={setConfirmDelete}
        title={`Delete “${autoresponder.name}”?`}
        description="All emails in this sequence are deleted and stop sending immediately."
        confirmLabel="Delete autoresponder"
        onConfirm={() => remove.mutateAsync({ id: autoresponder.id })}
      />
    </Card>
  )
}

export function AutorespondersTab({ brandId, listId }: { brandId: string; listId: string }) {
  const [createOpen, setCreateOpen] = React.useState(false)
  const [addingTo, setAddingTo] = React.useState<Autoresponder | null>(null)
  const { data, isPending } = useSdkQuery("AutorespondersForList", { listId, first: 50 })
  const autoresponders = data?.list?.autoresponders.nodes ?? []
  const dateFields = (data?.list?.customFields ?? [])
    .filter((f: { type: SchemaCustomFieldType }) => f.type === "DATE")
    .map((f) => f.name)

  return (
    <div className="flex flex-col gap-4">
      <div className="flex items-center justify-between gap-2">
        <p className="text-sm text-muted-foreground">Automated email sequences triggered by signup or a date field.</p>
        <Button onClick={() => setCreateOpen(true)}>
          <PlusIcon data-icon="inline-start" />
          New autoresponder
        </Button>
      </div>
      {isPending ? (
        <div className="grid gap-4 lg:grid-cols-2">
          <Skeleton className="h-64 rounded-xl" />
          <Skeleton className="h-64 rounded-xl" />
        </div>
      ) : autoresponders.length === 0 ? (
        <Empty className="border">
          <EmptyHeader>
            <EmptyMedia variant="icon">
              <WorkflowIcon />
            </EmptyMedia>
            <EmptyTitle>No autoresponders yet</EmptyTitle>
            <EmptyDescription>Welcome new subscribers, onboard them over a few days, or celebrate birthdays.</EmptyDescription>
          </EmptyHeader>
          <EmptyContent>
            <Button variant="outline" onClick={() => setCreateOpen(true)}>
              <PlusIcon data-icon="inline-start" />
              New autoresponder
            </Button>
          </EmptyContent>
        </Empty>
      ) : (
        <div className="grid gap-4 lg:grid-cols-2">
          {autoresponders.map((ar) => (
            <AutoresponderCard
              key={ar.id}
              brandId={brandId}
              listId={listId}
              autoresponder={ar}
              onAddEmail={() => setAddingTo(ar)}
            />
          ))}
        </div>
      )}
      <CreateAutoresponderDialog listId={listId} dateFields={dateFields} open={createOpen} onOpenChange={setCreateOpen} />
      <AddEmailDialog
        brandId={brandId}
        listId={listId}
        autoresponder={addingTo}
        onOpenChange={(open) => !open && setAddingTo(null)}
      />
    </div>
  )
}
