"use client"

import { Input } from "@/components/ui/input"
import type { SchemaCustomFieldType } from "@/gql/sdk"

/** Value input for a custom field: date picker for DATE, text otherwise. */
export function CustomFieldInput({
  id,
  type,
  value,
  onChange,
}: {
  id: string
  type: SchemaCustomFieldType
  value: string
  onChange: (value: string) => void
}) {
  return (
    <Input
      id={id}
      type={type === "DATE" ? "date" : "text"}
      value={value}
      onChange={(e) => onChange(e.target.value)}
    />
  )
}
