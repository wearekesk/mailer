"use client"

import * as React from "react"
import Link from "next/link"
import {
  ArrowRightIcon,
  BellIcon,
  CalendarClockIcon,
  EllipsisIcon,
  MailIcon,
  PencilIcon,
  PlusIcon,
  Trash2Icon,
  WebhookIcon,
  WorkflowIcon,
} from "lucide-react"

import { useAccess } from "@/components/shell/me-context"
import { ConfirmDialog } from "@/components/confirm-dialog"
import { columnHelper, DataTable, type DataTableColumn } from "@/components/data-table/data-table"
import { PageBody, PageHeader } from "@/components/page-header"
import { SetBreadcrumbs } from "@/components/shell/breadcrumbs"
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
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu"
import {
  Empty,
  EmptyContent,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "@/components/ui/empty"
import { Skeleton } from "@/components/ui/skeleton"
import { Switch } from "@/components/ui/switch"
import type { AutomationRuleFieldsFragment, SchemaRuleAction, SchemaRuleTrigger } from "@/gql/sdk"
import { formatNumber } from "@/lib/format"
import { useSdkMutation, useSdkQuery } from "@/lib/graphql/hooks"
import { brandHref } from "@/lib/routes"
import { canEditRule } from "./rule-access"
import { ACTIONS, RuleDialog, TRIGGERS } from "./rule-dialog"

type Rule = AutomationRuleFieldsFragment

function RuleEnabledSwitch({ rule }: { rule: Rule }) {
  const toggle = useSdkMutation("AutomationSetRuleEnabled", {
    invalidate: ["AutomationOverview"],
    successMessage: (d) => (d.setRuleEnabled.enabled ? "Rule enabled" : "Rule paused"),
  })
  return (
    <Switch
      checked={rule.enabled}
      disabled={toggle.isPending}
      onCheckedChange={(enabled) => toggle.mutate({ id: rule.id, enabled })}
      aria-label={rule.enabled ? "Pause rule" : "Enable rule"}
    />
  )
}

export function AutomationView({ brandId }: { brandId: string }) {
  const access = useAccess()
  const { data, isPending } = useSdkQuery("AutomationOverview", { brandId })
  const formOptions = useSdkQuery("FormOptions", { brandId }, { enabled: access.forms })
  const [editing, setEditing] = React.useState<Rule | null>(null)
  const [dialogOpen, setDialogOpen] = React.useState(false)
  const [toDelete, setToDelete] = React.useState<Rule | null>(null)
  const remove = useSdkMutation("AutomationDeleteRule", {
    invalidate: ["AutomationOverview"],
    successMessage: "Rule deleted",
  })

  const brand = data?.brand
  const rules = brand?.rules.nodes ?? []
  const autoresponders = brand?.autoresponders.nodes ?? []
  const lists = brand?.lists.nodes ?? []

  function openNew() {
    setEditing(null)
    setDialogOpen(true)
  }

  const h = columnHelper<Rule>()
  const columns = h.columns([
    h.accessor("trigger", {
      header: "When",
      cell: ({ row }) => (
        <span className="font-medium">
          {TRIGGERS.find((t) => t.value === (row.original.trigger as SchemaRuleTrigger))?.label}
        </span>
      ),
    }),
    h.accessor("action", {
      header: "Then",
      cell: ({ row }) => {
        const r = row.original
        const isHook = (r.action as SchemaRuleAction) === "WEBHOOK"
        return (
          <div className="flex min-w-0 items-center gap-2">
            <Badge variant="outline">
              {isHook ? <WebhookIcon /> : <BellIcon />}
              {ACTIONS.find((a) => a.value === (r.action as SchemaRuleAction))?.label}
            </Badge>
            <span className="max-w-56 truncate text-muted-foreground">
              {isHook ? r.webhookUrl : r.notificationEmail}
            </span>
          </div>
        )
      },
    }),
    h.display({
      id: "scope",
      header: "Scope",
      cell: ({ row }) => {
        const r = row.original
        if (!r.list && !r.autoresponder && !r.form) return <span className="text-muted-foreground">All</span>
        return (
          <div className="flex flex-wrap gap-1">
            {r.form && <Badge variant="secondary">{r.form.name}</Badge>}
            {r.list && <Badge variant="secondary">{r.list.name}</Badge>}
            {r.autoresponder && <Badge variant="secondary">{r.autoresponder.name}</Badge>}
          </div>
        )
      },
    }),
    h.accessor("enabled", {
      header: "Enabled",
      cell: ({ row }) => <RuleEnabledSwitch rule={row.original} />,
    }),
    h.display({
      id: "actions",
      header: () => <span className="sr-only">Actions</span>,
      cell: ({ row }) => (
        <div className="flex justify-end">
          <DropdownMenu>
            <DropdownMenuTrigger render={<Button variant="ghost" size="icon-sm" aria-label="Rule actions" />}>
              <EllipsisIcon />
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end">
              {canEditRule(row.original.trigger as SchemaRuleTrigger, access.forms) && (
                <>
                  <DropdownMenuGroup>
                    <DropdownMenuItem
                      onClick={() => {
                        setEditing(row.original)
                        setDialogOpen(true)
                      }}
                    >
                      <PencilIcon />
                      Edit
                    </DropdownMenuItem>
                  </DropdownMenuGroup>
                  <DropdownMenuSeparator />
                </>
              )}
              <DropdownMenuGroup>
                <DropdownMenuItem variant="destructive" onClick={() => setToDelete(row.original)}>
                  <Trash2Icon />
                  Delete
                </DropdownMenuItem>
              </DropdownMenuGroup>
            </DropdownMenuContent>
          </DropdownMenu>
        </div>
      ),
    }),
  ]) as DataTableColumn<Rule>[]

  return (
    <PageBody>
      <SetBreadcrumbs brandId={brandId} items={[{ label: "Automation" }]} />
      <PageHeader
        title="Automation"
        description="Rules react to subscriber, campaign and form events. Autoresponders send email sequences."
        actions={
          access.writeRules && (
            <Button onClick={openNew}>
              <PlusIcon data-icon="inline-start" />
              New rule
            </Button>
          )
        }
      />

      <Card>
        <CardHeader>
          <CardTitle>Rules</CardTitle>
          <CardDescription>
            {formatNumber(brand?.rules.totalCount)} rule{brand?.rules.totalCount === 1 ? "" : "s"}
          </CardDescription>
        </CardHeader>
        <CardContent>
          <DataTable
            columns={columns}
            data={rules}
            getRowId={(r) => r.id}
            loading={isPending}
            empty={
              <Empty>
                <EmptyHeader>
                  <EmptyMedia variant="icon">
                    <WorkflowIcon />
                  </EmptyMedia>
                  <EmptyTitle>No rules yet</EmptyTitle>
                  <EmptyDescription>
                    Get an email when someone subscribes, or push events to your CRM with a webhook.
                  </EmptyDescription>
                </EmptyHeader>
                {access.writeRules && (
                  <EmptyContent>
                    <Button variant="outline" onClick={openNew}>
                      <PlusIcon data-icon="inline-start" />
                      Create a rule
                    </Button>
                  </EmptyContent>
                )}
              </Empty>
            }
          />
        </CardContent>
      </Card>

      <div className="flex flex-col gap-4">
        <div className="flex flex-col gap-1">
          <h2 className="font-heading text-lg font-semibold">Autoresponders</h2>
          <p className="text-sm text-muted-foreground">
            Email sequences live on their list. Open one to edit its emails and timing.
          </p>
        </div>
        {isPending ? (
          <div className="grid gap-4 md:grid-cols-2 xl:grid-cols-3">
            {Array.from({ length: 3 }).map((_, i) => (
              <Skeleton key={i} className="h-36 rounded-xl" />
            ))}
          </div>
        ) : autoresponders.length === 0 ? (
          <Empty className="border">
            <EmptyHeader>
              <EmptyMedia variant="icon">
                <CalendarClockIcon />
              </EmptyMedia>
              <EmptyTitle>No autoresponders</EmptyTitle>
              <EmptyDescription>
                Create a welcome series or birthday email from a list&apos;s Autoresponders tab.
              </EmptyDescription>
            </EmptyHeader>
            <EmptyContent>
              <Button variant="outline" render={<Link href={brandHref(brandId, "lists")} />} nativeButton={false}>
                Go to lists
              </Button>
            </EmptyContent>
          </Empty>
        ) : (
          <div className="grid gap-4 md:grid-cols-2 xl:grid-cols-3">
            {autoresponders.map((ar) => {
              const enabled = ar.emails.nodes.filter((e) => e.enabled).length
              const href = brandHref(
                brandId,
                `lists/${encodeURIComponent(ar.list.id)}?tab=autoresponders&autoresponder=${encodeURIComponent(ar.id)}`
              )
              return (
                <Card key={ar.id}>
                  <CardHeader>
                    <CardTitle className="truncate">{ar.name}</CardTitle>
                    <CardDescription className="truncate">{ar.list.name}</CardDescription>
                    <CardAction>
                      <Badge variant="outline">
                        {ar.type === "SIGNUP" ? "After signup" : `On ${ar.customField ?? "date field"}`}
                      </Badge>
                    </CardAction>
                  </CardHeader>
                  <CardContent className="flex items-center gap-2 text-sm text-muted-foreground">
                    <MailIcon className="size-4" />
                    {formatNumber(ar.emails.totalCount)} email{ar.emails.totalCount === 1 ? "" : "s"} ·{" "}
                    {formatNumber(enabled)} active
                  </CardContent>
                  <CardFooter>
                    <Button variant="ghost" size="sm" render={<Link href={href} />} nativeButton={false}>
                      Open sequence
                      <ArrowRightIcon data-icon="inline-end" />
                    </Button>
                  </CardFooter>
                </Card>
              )
            })}
          </div>
        )}
      </div>

      <RuleDialog
        brandId={brandId}
        open={dialogOpen}
        onOpenChange={setDialogOpen}
        rule={editing}
        lists={lists}
        autoresponders={autoresponders.map((a) => ({ id: a.id, name: a.name }))}
        forms={access.forms ? (formOptions.data?.brand?.forms.nodes ?? []) : null}
      />
      <ConfirmDialog
        open={toDelete !== null}
        onOpenChange={(open) => !open && setToDelete(null)}
        title="Delete this rule?"
        description="It stops firing immediately."
        onConfirm={async () => {
          if (toDelete) await remove.mutateAsync({ id: toDelete.id })
        }}
      />
    </PageBody>
  )
}
