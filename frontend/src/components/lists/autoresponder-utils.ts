import type { SchemaAutoresponderType, SchemaDelayUnit } from "@/gql/sdk"

export const DELAY_UNITS: { value: SchemaDelayUnit; label: string; singular: string }[] = [
  { value: "MINUTES", label: "Minutes", singular: "minute" },
  { value: "HOURS", label: "Hours", singular: "hour" },
  { value: "DAYS", label: "Days", singular: "day" },
  { value: "WEEKS", label: "Weeks", singular: "week" },
  { value: "MONTHS", label: "Months", singular: "month" },
]

export function delayLabel(amount: number, unit: SchemaDelayUnit, type?: SchemaAutoresponderType): string {
  if (amount <= 0) return type === "CUSTOM_FIELD_DATE" ? "On the date" : "Immediately"
  const u = DELAY_UNITS.find((d) => d.value === unit)?.singular ?? unit.toLowerCase()
  return `${type === "CUSTOM_FIELD_DATE" ? "" : "After "}${amount} ${u}${amount === 1 ? "" : "s"}${
    type === "CUSTOM_FIELD_DATE" ? " after the date" : ""
  }`.trim()
}

export const AUTORESPONDER_TYPE_LABEL: Record<SchemaAutoresponderType, string> = {
  SIGNUP: "After signup",
  CUSTOM_FIELD_DATE: "On a date field",
}
