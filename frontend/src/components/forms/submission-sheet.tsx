"use client"

import * as React from "react"
import Link from "next/link"
import { ArrowRightIcon } from "lucide-react"

import { Button } from "@/components/ui/button"
import { FieldSeparator } from "@/components/ui/field"
import { Item, ItemContent, ItemDescription, ItemGroup, ItemTitle } from "@/components/ui/item"
import { Sheet, SheetContent, SheetDescription, SheetFooter, SheetHeader, SheetTitle } from "@/components/ui/sheet"
import type { FormFieldDefFieldsFragment, FormSubmissionFieldsFragment } from "@/gql/sdk"
import { formatDateTime } from "@/lib/format"
import { brandHref } from "@/lib/routes"
import { displayValue, OUTCOME_LABEL } from "./form-utils"

interface Fact {
  label: string
  value: React.ReactNode
  wide?: boolean
}

function Facts({ facts }: { facts: Fact[] }) {
  return (
    <ItemGroup className="grid grid-cols-2 gap-2">
      {facts.map((fact) => (
        <Item key={fact.label} variant="muted" size="sm" className={fact.wide ? "col-span-2" : undefined}>
          <ItemContent className="min-w-0">
            <ItemDescription>{fact.label}</ItemDescription>
            <ItemTitle className="w-full break-words whitespace-pre-wrap">{fact.value}</ItemTitle>
          </ItemContent>
        </Item>
      ))}
    </ItemGroup>
  )
}

/** Field facts in the form's order, then values of fields the form no longer has. */
function fieldFacts(values: unknown, defs: FormFieldDefFieldsFragment[]): Fact[] {
  const stored = values && typeof values === "object" && !Array.isArray(values) ? (values as Record<string, unknown>) : {}
  const known = new Set(defs.map((d) => d.name))
  return [
    ...defs.map((d) => ({ label: d.label || d.name, value: displayValue(stored[d.name]), wide: true })),
    ...Object.keys(stored)
      .filter((k) => !known.has(k))
      .map((k) => ({ label: k, value: displayValue(stored[k]), wide: true })),
  ]
}

function utmFacts(utm: unknown): Fact[] {
  if (!utm || typeof utm !== "object" || Array.isArray(utm)) return []
  return Object.entries(utm as Record<string, unknown>).map(([k, v]) => ({ label: `UTM ${k}`, value: displayValue(v) }))
}

function SubmissionDetails({
  brandId,
  submission: s,
  fields,
}: {
  brandId: string
  submission: FormSubmissionFieldsFragment
  fields: FormFieldDefFieldsFragment[]
}) {
  const values = fieldFacts(s.fields, fields)
  return (
    <div className="flex min-h-0 flex-1 flex-col gap-6 overflow-y-auto px-4 pb-4">
      <FieldSeparator>Values</FieldSeparator>
      <Facts
        facts={[
          { label: "Email", value: s.email, wide: true },
          { label: "Name", value: s.name || "—", wide: true },
          ...values,
          { label: "Message", value: s.message || "—", wide: true },
        ]}
      />
      <FieldSeparator>Consent</FieldSeparator>
      <Facts
        facts={[
          { label: "Processing", value: s.consent.processing ? "Yes" : "No" },
          { label: "Marketing", value: s.consent.marketing ? "Yes" : "No" },
          { label: "Given", value: formatDateTime(s.consent.givenAt), wide: true },
          { label: "Wording shown", value: s.consent.text || "—", wide: true },
        ]}
      />
      <FieldSeparator>Source</FieldSeparator>
      <Facts
        facts={[
          { label: "Page", value: s.pageUrl || "—", wide: true },
          { label: "Referrer", value: s.referrer || "—", wide: true },
          ...utmFacts(s.utm),
          { label: "Country", value: s.country || "—" },
          { label: "Language", value: s.locale || "—" },
        ]}
      />
      <FieldSeparator>Subscription</FieldSeparator>
      <Facts
        facts={[
          { label: "Result", value: s.outcome ? OUTCOME_LABEL[s.outcome] : "Not subscribed" },
          { label: "Submitted", value: formatDateTime(s.createdAt) },
        ]}
      />
      {s.subscriber && (
        <SheetFooter className="p-0">
          <Button
            variant="outline"
            render={
              <Link
                href={brandHref(
                  brandId,
                  `lists/${encodeURIComponent(s.subscriber.list.id)}?subscriber=${encodeURIComponent(s.subscriber.id)}`
                )}
              />
            }
            nativeButton={false}
          >
            Open subscriber
            <ArrowRightIcon data-icon="inline-end" />
          </Button>
        </SheetFooter>
      )}
    </div>
  )
}

export function SubmissionSheet({
  brandId,
  submission,
  fields,
  open,
  onOpenChange,
}: {
  brandId: string
  submission: FormSubmissionFieldsFragment | null
  fields: FormFieldDefFieldsFragment[]
  open: boolean
  onOpenChange: (open: boolean) => void
}) {
  return (
    <Sheet open={open && !!submission} onOpenChange={onOpenChange}>
      <SheetContent className="w-full gap-0 sm:max-w-md">
        <SheetHeader>
          <SheetTitle className="truncate">{submission?.email ?? "Submission"}</SheetTitle>
          <SheetDescription>{submission && `Submitted ${formatDateTime(submission.createdAt)}`}</SheetDescription>
        </SheetHeader>
        {submission && <SubmissionDetails brandId={brandId} submission={submission} fields={fields} />}
      </SheetContent>
    </Sheet>
  )
}
