"use client"

import * as React from "react"

import { MultiSelect } from "@/components/multi-select"
import { useMe } from "@/components/shell/me-context"
import { Field, FieldDescription, FieldLabel, FieldLegend, FieldSet } from "@/components/ui/field"
import { RadioGroup, RadioGroupItem } from "@/components/ui/radio-group"
import { useSdkQuery } from "@/lib/graphql/hooks"

/** `null` = every brand (including future ones); otherwise the chosen brand ids. */
export function BrandAccessField({
  value,
  onChange,
  idPrefix = "brands",
  error,
}: {
  value: string[] | null
  onChange: (value: string[] | null) => void
  idPrefix?: string
  error?: string
}) {
  const me = useMe()
  const { data } = useSdkQuery("ShellBrands", undefined)
  const options = (data?.brands.nodes ?? []).map((b) => ({ value: b.id, label: b.name }))
  // Someone limited to some brands can only hand out those.
  const allowAll = me.brandScope == null

  return (
    <FieldSet>
      <FieldLegend variant="label">Brands</FieldLegend>
      <RadioGroup
        value={value === null ? "all" : "some"}
        onValueChange={(v) => onChange(v === "all" ? null : (value ?? []))}
      >
        <Field orientation="horizontal" data-disabled={!allowAll || undefined}>
          <RadioGroupItem value="all" id={`${idPrefix}-all`} disabled={!allowAll} />
          <FieldLabel htmlFor={`${idPrefix}-all`} className="font-normal">
            All brands, including ones created later
          </FieldLabel>
        </Field>
        <Field orientation="horizontal">
          <RadioGroupItem value="some" id={`${idPrefix}-some`} />
          <FieldLabel htmlFor={`${idPrefix}-some`} className="font-normal">
            Only selected brands
          </FieldLabel>
        </Field>
      </RadioGroup>
      {value !== null && (
        <Field data-invalid={!!error || undefined}>
          <MultiSelect
            id={`${idPrefix}-select`}
            options={options}
            value={value}
            onChange={onChange}
            placeholder="Choose brands…"
          />
          {error ? <FieldDescription>{error}</FieldDescription> : null}
        </Field>
      )}
    </FieldSet>
  )
}
