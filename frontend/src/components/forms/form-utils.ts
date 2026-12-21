import { z } from "zod"

import type {
  FormDetailFieldsFragment,
  SchemaFormFieldKind,
  SchemaFormInput,
  SchemaFormSubscribeMode,
  SchemaSubscribeOutcome,
} from "@/gql/sdk"

export const FIELD_KINDS: { value: SchemaFormFieldKind; label: string }[] = [
  { value: "TEXT", label: "Text" },
  { value: "LONG_TEXT", label: "Long text" },
  { value: "EMAIL", label: "Email" },
  { value: "PHONE", label: "Phone" },
  { value: "NUMBER", label: "Number" },
  { value: "URL", label: "URL" },
  { value: "DATE", label: "Date" },
  { value: "CHECKBOX", label: "Checkbox" },
  { value: "SELECT", label: "Dropdown" },
  { value: "RADIO", label: "Radio" },
  { value: "MULTI_SELECT", label: "Checkboxes" },
]

export const KIND_LABEL = Object.fromEntries(FIELD_KINDS.map((k) => [k.value, k.label])) as Record<
  SchemaFormFieldKind,
  string
>

export const SUBSCRIBE_MODES: { value: SchemaFormSubscribeMode; label: string; description: string }[] = [
  { value: "ALWAYS", label: "Always", description: "Every submission subscribes the submitter to the list." },
  {
    value: "WITH_MARKETING_CONSENT",
    label: "Only with marketing consent",
    description: "Only submissions that include marketing consent subscribe the submitter.",
  },
  { value: "NEVER", label: "Never", description: "Submissions are stored. Nobody is subscribed." },
]

export const MODE_LABEL = Object.fromEntries(SUBSCRIBE_MODES.map((m) => [m.value, m.label])) as Record<
  SchemaFormSubscribeMode,
  string
>

export const OUTCOME_LABEL: Record<SchemaSubscribeOutcome, string> = {
  SUBSCRIBED: "Subscribed",
  ALREADY_SUBSCRIBED: "Already subscribed",
  CONFIRMATION_SENT: "Confirmation sent",
  SUPPRESSED: "Suppressed",
  BOUNCED: "Bounced",
  INVALID_LIST: "List missing",
  UNSUBSCRIBED: "Unsubscribed earlier",
}

/**
 * Whether the viewer may create or edit forms. A form's list is part of its
 * definition, and binding a list lets submissions subscribe people, so the
 * server wants lists:read and subscribers:write as well as forms:write.
 */
export function canEditForms(access: { writeForms: boolean; lists: boolean; writeSubscribers: boolean }): boolean {
  return access.writeForms && access.lists && access.writeSubscribers
}

export const MAX_FIELDS = 50
export const MAX_OPTIONS = 100
const RESERVED = ["email", "name", "locale", "message"]
const KIND_VALUES = FIELD_KINDS.map((k) => k.value) as [SchemaFormFieldKind, ...SchemaFormFieldKind[]]

/** Kinds whose values are picked from the field's options. */
export const hasOptions = (kind: SchemaFormFieldKind) =>
  kind === "SELECT" || kind === "RADIO" || kind === "MULTI_SELECT"

const optionSchema = z.object({ value: z.string(), label: z.string() })

const fieldSchema = z.object({
  name: z.string(),
  label: z.string().max(200, "Use at most 200 characters."),
  kind: z.enum(KIND_VALUES),
  hint: z.string().max(500, "Use at most 500 characters."),
  placeholder: z.string().max(150, "Use at most 150 characters."),
  required: z.boolean(),
  syncToList: z.boolean(),
  options: z.array(optionSchema),
})

export const formSchema = z
  .object({
    name: z.string().trim().min(1, "Give the form a name.").max(150, "Use at most 150 characters."),
    listId: z.string().nullable(),
    subscribeMode: z.enum(["ALWAYS", "WITH_MARKETING_CONSENT", "NEVER"]),
    fields: z.array(fieldSchema).max(MAX_FIELDS, `A form can have at most ${MAX_FIELDS} fields.`),
  })
  .superRefine((v, ctx) => {
    if (v.subscribeMode !== "NEVER" && !v.listId) {
      ctx.addIssue({ code: "custom", path: ["listId"], message: "Choose a list, or set the mode to Never." })
    }
    const names = new Set<string>()
    v.fields.forEach((f, i) => {
      const name = f.name.trim()
      if (!name) {
        ctx.addIssue({ code: "custom", path: ["fields", i, "name"], message: "Enter a field name." })
      } else if (RESERVED.includes(name.toLowerCase())) {
        ctx.addIssue({
          code: "custom",
          path: ["fields", i, "name"],
          message: "email, name, locale and message are reserved field names.",
        })
      } else if (names.has(name.toLowerCase())) {
        ctx.addIssue({ code: "custom", path: ["fields", i, "name"], message: "Field names must be unique." })
      }
      names.add(name.toLowerCase())
      if (f.syncToList && !v.listId) {
        ctx.addIssue({ code: "custom", path: ["fields", i, "syncToList"], message: "Choose a list to copy this field to." })
      }
      if (!hasOptions(f.kind)) return
      if (f.options.length === 0) {
        ctx.addIssue({ code: "custom", path: ["fields", i, "options"], message: "Add at least one option." })
      }
      if (f.options.length > MAX_OPTIONS) {
        ctx.addIssue({
          code: "custom",
          path: ["fields", i, "options"],
          message: `A field can have at most ${MAX_OPTIONS} options.`,
        })
      }
      const values = new Set<string>()
      f.options.forEach((o, j) => {
        const value = o.value.trim()
        const at = ["fields", i, "options", j, "value"]
        if (!value) ctx.addIssue({ code: "custom", path: at, message: "Enter a value." })
        else if (value.length > 100) ctx.addIssue({ code: "custom", path: at, message: "Use at most 100 characters." })
        else if (value.includes("%s%")) ctx.addIssue({ code: "custom", path: at, message: "Values may not contain %s%." })
        else if (values.has(value)) ctx.addIssue({ code: "custom", path: at, message: "Values must be unique." })
        values.add(value)
        if (o.label.trim().length > 150) {
          ctx.addIssue({
            code: "custom",
            path: ["fields", i, "options", j, "label"],
            message: "Use at most 150 characters.",
          })
        }
      })
    })
  })

export type FormValues = z.infer<typeof formSchema>
export type FieldValues = FormValues["fields"][number]

export const emptyField = (): FieldValues => ({
  name: "",
  label: "",
  kind: "TEXT",
  hint: "",
  placeholder: "",
  required: false,
  syncToList: false,
  options: [],
})

export const emptyForm = (): FormValues => ({ name: "", listId: null, subscribeMode: "ALWAYS", fields: [] })

/** Editor values from a stored form. */
export function toValues(form: FormDetailFieldsFragment): FormValues {
  return {
    name: form.name,
    listId: form.list?.id ?? null,
    subscribeMode: form.subscribeMode,
    fields: form.fields.map((f) => ({
      name: f.name,
      label: f.label ?? "",
      kind: f.kind,
      hint: f.hint ?? "",
      placeholder: f.placeholder ?? "",
      required: f.required,
      syncToList: f.syncToList,
      options: f.options.map((o) => ({ value: o.value, label: o.label ?? "" })),
    })),
  }
}

const orNull = (v: string) => v.trim() || null

/** The `FormInput` for editor values. Options of kinds without options are dropped. */
export function toInput(v: FormValues): SchemaFormInput {
  return {
    name: v.name.trim(),
    listId: v.listId,
    subscribeMode: v.subscribeMode,
    fields: v.fields.map((f) => ({
      name: f.name.trim(),
      label: orNull(f.label),
      kind: f.kind,
      hint: orNull(f.hint),
      placeholder: orNull(f.placeholder),
      required: f.required,
      syncToList: f.syncToList,
      options: hasOptions(f.kind) ? f.options.map((o) => ({ value: o.value.trim(), label: orNull(o.label) })) : [],
    })),
  }
}

export interface ServerFieldError {
  /** Form path to set the error on. */
  path: string
  message: string
  /** The error is about copying the row's value to the list. */
  sync: boolean
}

/**
 * Route VALIDATION `extensions.field` values to editor paths. Definition
 * errors already use editor paths (`fields.<index>.<attr>`, `listId`, …);
 * list-sync errors name the field (`fields.<name>`) and land on that row's
 * "Copy to list field" switch.
 */
export function routeServerErrors(
  fieldErrors: Record<string, string>,
  fields: { name: string; syncToList: boolean }[]
): ServerFieldError[] {
  return Object.entries(fieldErrors).map(([key, message]) => {
    if (key.startsWith("fields.")) {
      const rest = key.slice("fields.".length).toLowerCase()
      const row = fields.findIndex((f) => f.syncToList && f.name.trim().toLowerCase() === rest)
      if (row >= 0) return { path: `fields.${row}.syncToList`, message, sync: true }
    }
    if (key === "fields") return { path: "fields.root", message, sync: false }
    return { path: key, message, sync: false }
  })
}

/** An example value for a field, as `submitForm` expects it. */
export function sampleValue(f: { kind: SchemaFormFieldKind; options: { value: string }[] }): unknown {
  switch (f.kind) {
    case "TEXT":
      return "Some text"
    case "LONG_TEXT":
      return "A longer answer"
    case "EMAIL":
      return "someone@example.com"
    case "PHONE":
      return "+1 555 0100"
    case "NUMBER":
      return 1
    case "URL":
      return "https://example.com"
    case "DATE":
      return "2026-01-31"
    case "CHECKBOX":
      return true
    case "SELECT":
    case "RADIO":
      return f.options[0]?.value ?? ""
    case "MULTI_SELECT":
      return f.options.slice(0, 1).map((o) => o.value)
  }
}

export const SUBMIT_MUTATION = `mutation SubmitForm($input: SubmitFormInput!) {
  submitForm(input: $input) {
    submission {
      id
    }
    outcome
  }
}`

/** Example `submitForm` variables for a form. */
export function exampleVariables(form: {
  id: string
  fields: { name: string; kind: SchemaFormFieldKind; options: { value: string }[] }[]
}) {
  return {
    input: {
      formId: form.id,
      email: "someone@example.com",
      name: "Alex Example",
      fields: Object.fromEntries(form.fields.map((f) => [f.name, sampleValue(f)])),
      consent: {
        processing: true,
        marketing: true,
        givenAt: "2026-01-31T12:00:00Z",
        text: "I agree to the privacy policy.",
      },
      source: { pageUrl: "https://example.com/contact" },
      clientIp: "203.0.113.7",
      idempotencyKey: "a-unique-id-per-submission",
    },
  }
}

/** A curl call of `submitForm` against `origin`, with the key read from `$MAILER_API_KEY`. */
export function exampleCurl(origin: string, variables: unknown): string {
  const body = JSON.stringify({ query: SUBMIT_MUTATION, variables }, null, 2).replace(/'/g, "'\\''")
  return [
    `curl ${origin}/graphql \\`,
    `  -H "Content-Type: application/json" \\`,
    `  -H "X-Api-Key: $MAILER_API_KEY" \\`,
    `  -d '${body}'`,
  ].join("\n")
}

/** A stored submission value as text. */
export function displayValue(value: unknown): string {
  if (value === null || value === undefined || value === "") return "—"
  if (typeof value === "boolean") return value ? "Yes" : "No"
  if (Array.isArray(value)) return value.length ? value.map(displayValue).join(", ") : "—"
  if (typeof value === "object") return JSON.stringify(value)
  return String(value)
}
