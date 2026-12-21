import { describe, expect, test } from "bun:test"

import { canEditRule } from "./rule-access"

describe("canEditRule", () => {
  test("form-submitted rules need forms:read", () => {
    expect(canEditRule("FORM_SUBMITTED", true)).toBe(true)
    expect(canEditRule("FORM_SUBMITTED", false)).toBe(false)
  })

  test("other triggers don't depend on forms:read", () => {
    for (const trigger of ["SUBSCRIBE", "UNSUBSCRIBE", "CAMPAIGN_SENDING", "CAMPAIGN_SENT"] as const) {
      expect(canEditRule(trigger, false)).toBe(true)
      expect(canEditRule(trigger, true)).toBe(true)
    }
  })
})
