import { describe, expect, test } from "bun:test"

import {
  canEditForms,
  displayValue,
  emptyField,
  exampleCurl,
  exampleVariables,
  formSchema,
  routeServerErrors,
  toInput,
  toValues,
  type FormValues,
} from "./form-utils"

const field = (over: Partial<FormValues["fields"][number]> = {}) => ({ ...emptyField(), name: "company", ...over })
const values = (over: Partial<FormValues> = {}): FormValues => ({
  name: "Contact",
  listId: "list_1",
  subscribeMode: "ALWAYS",
  fields: [field()],
  ...over,
})
const issues = (v: FormValues) => {
  const r = formSchema.safeParse(v)
  return r.success ? {} : Object.fromEntries(r.error.issues.map((i) => [i.path.join("."), i.message]))
}

describe("routeServerErrors", () => {
  test("keeps definition paths", () => {
    const out = routeServerErrors(
      { "fields.1.name": "dup", "fields.0.options.2.value": "bad", listId: "need list", name: "empty" },
      [field(), field({ name: "other" })]
    )
    expect(out).toEqual([
      { path: "fields.1.name", message: "dup", sync: false },
      { path: "fields.0.options.2.value", message: "bad", sync: false },
      { path: "listId", message: "need list", sync: false },
      { path: "name", message: "empty", sync: false },
    ])
  })

  test("puts list-sync errors on the row named in the path", () => {
    const rows = [field({ name: "Company" }), field({ name: " Role ", syncToList: true })]
    expect(routeServerErrors({ "fields.Role": "The list has no Text field named Role" }, rows)).toEqual([
      { path: "fields.1.syncToList", message: "The list has no Text field named Role", sync: true },
    ])
  })

  test("prefers a synced row whose name looks like an index path", () => {
    const rows = [field({ name: "0.name", syncToList: true })]
    expect(routeServerErrors({ "fields.0.name": "missing" }, rows)[0]).toMatchObject({ path: "fields.0.syncToList" })
    expect(routeServerErrors({ "fields.0.name": "bad" }, [field({ name: "0.name" })])[0]).toMatchObject({
      path: "fields.0.name",
    })
  })

  test("sends array-level errors to root", () => {
    expect(routeServerErrors({ fields: "too many" }, [])[0]).toEqual({ path: "fields.root", message: "too many", sync: false })
  })
})

describe("toInput", () => {
  test("trims, nulls empty text and drops options of kinds without options", () => {
    const input = toInput(
      values({
        name: "  Contact ",
        fields: [
          field({ name: " a ", label: " ", hint: "Help", options: [{ value: "x", label: "" }] }),
          field({ name: "b", kind: "SELECT", options: [{ value: " x ", label: " X " }, { value: "y", label: "" }] }),
        ],
      })
    )
    expect(input.name).toBe("Contact")
    expect(input.fields?.[0]).toEqual({
      name: "a",
      label: null,
      kind: "TEXT",
      hint: "Help",
      placeholder: null,
      required: false,
      syncToList: false,
      options: [],
    })
    expect(input.fields?.[1]?.options).toEqual([
      { value: "x", label: "X" },
      { value: "y", label: null },
    ])
  })

  test("round-trips a stored form", () => {
    const stored = {
      id: "form_1",
      name: "Contact",
      subscribeMode: "NEVER" as const,
      submissionCount: 0,
      createdAt: "",
      updatedAt: "",
      list: null,
      fields: [
        {
          name: "size",
          label: null,
          kind: "RADIO" as const,
          required: true,
          hint: null,
          placeholder: null,
          syncToList: false,
          options: [{ value: "S", label: "Small" }],
        },
      ],
    }
    expect(toInput(toValues(stored))).toEqual({
      name: "Contact",
      listId: null,
      subscribeMode: "NEVER",
      fields: [
        {
          name: "size",
          label: null,
          kind: "RADIO",
          required: true,
          hint: null,
          placeholder: null,
          syncToList: false,
          options: [{ value: "S", label: "Small" }],
        },
      ],
    })
  })
})

describe("formSchema", () => {
  test("accepts a valid form", () => {
    expect(issues(values())).toEqual({})
    expect(issues(values({ listId: null, subscribeMode: "NEVER" }))).toEqual({})
  })

  test("needs a list unless the mode is Never", () => {
    expect(Object.keys(issues(values({ listId: null })))).toEqual(["listId"])
  })

  test("checks field names", () => {
    const out = issues(values({ fields: [field({ name: "" }), field({ name: "Email" }), field(), field({ name: "COMPANY" })] }))
    expect(Object.keys(out).sort()).toEqual(["fields.0.name", "fields.1.name", "fields.3.name"])
  })

  test("checks options only for kinds with options", () => {
    expect(issues(values({ fields: [field({ kind: "TEXT", options: [{ value: "", label: "" }] })] }))).toEqual({})
    expect(Object.keys(issues(values({ fields: [field({ kind: "SELECT" })] })))).toEqual(["fields.0.options"])
    const opts = [
      { value: "a", label: "" },
      { value: "a", label: "" },
      { value: "", label: "" },
      { value: "x%s%y", label: "" },
      { value: "b", label: "l".repeat(151) },
    ]
    expect(Object.keys(issues(values({ fields: [field({ kind: "MULTI_SELECT", options: opts })] }))).sort()).toEqual([
      "fields.0.options.1.value",
      "fields.0.options.2.value",
      "fields.0.options.3.value",
      "fields.0.options.4.label",
    ])
    const many = Array.from({ length: 101 }, (_, i) => ({ value: `v${i}`, label: "" }))
    expect(Object.keys(issues(values({ fields: [field({ kind: "RADIO", options: many })] })))).toEqual(["fields.0.options"])
  })

  test("needs a list to copy a field to", () => {
    const out = issues(values({ listId: null, subscribeMode: "NEVER", fields: [field({ syncToList: true })] }))
    expect(Object.keys(out)).toEqual(["fields.0.syncToList"])
  })

  test("limits hint and placeholder length", () => {
    const out = issues(values({ fields: [field({ hint: "h".repeat(501), placeholder: "p".repeat(151) })] }))
    expect(Object.keys(out).sort()).toEqual(["fields.0.hint", "fields.0.placeholder"])
  })
})

describe("examples", () => {
  const form = {
    id: "form_1",
    fields: [
      { name: "size", kind: "SELECT" as const, options: [{ value: "M" }] },
      { name: "topics", kind: "MULTI_SELECT" as const, options: [{ value: "a" }, { value: "b" }] },
      { name: "ok", kind: "CHECKBOX" as const, options: [] },
      { name: "seats", kind: "NUMBER" as const, options: [] },
    ],
  }

  test("builds values that match each kind", () => {
    expect(exampleVariables(form).input.fields).toEqual({ size: "M", topics: ["a"], ok: true, seats: 1 })
    expect(exampleVariables(form).input.formId).toBe("form_1")
  })

  test("curl quotes the body for the shell and uses the origin", () => {
    const curl = exampleCurl("https://mail.example.com", { note: "it's" })
    expect(curl.startsWith("curl https://mail.example.com/graphql \\\n")).toBe(true)
    expect(curl).toContain(`-H "X-Api-Key: $MAILER_API_KEY"`)
    expect(curl).toContain(`"note": "it'\\''s"`)
  })
})

describe("displayValue", () => {
  test("formats stored values", () => {
    expect(displayValue(true)).toBe("Yes")
    expect(displayValue(false)).toBe("No")
    expect(displayValue(["a", "b"])).toBe("a, b")
    expect(displayValue([])).toBe("—")
    expect(displayValue(null)).toBe("—")
    expect(displayValue("")).toBe("—")
    expect(displayValue(3)).toBe("3")
  })
})

describe("canEditForms", () => {
  test("needs forms:write, lists:read and subscribers:write", () => {
    expect(canEditForms({ writeForms: true, lists: true, writeSubscribers: true })).toBe(true)
    expect(canEditForms({ writeForms: false, lists: true, writeSubscribers: true })).toBe(false)
    expect(canEditForms({ writeForms: true, lists: false, writeSubscribers: true })).toBe(false)
    expect(canEditForms({ writeForms: true, lists: true, writeSubscribers: false })).toBe(false)
  })
})
