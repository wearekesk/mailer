import type { SchemaSubscriberSource } from "@/gql/sdk"

export const SOURCE_LABEL: Record<SchemaSubscriberSource, string> = {
  APP: "Added in app",
  API: "API",
  IMPORT: "CSV import",
  FORM: "Signup form",
  UNKNOWN: "Unknown",
}
