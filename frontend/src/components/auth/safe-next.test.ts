import { describe, expect, test } from "bun:test"

import { safeNext } from "./safe-next"

const ORIGIN = "https://mail.example.com"
const check = (next: string | null | undefined) => safeNext(next, "/", ORIGIN)

describe("safeNext", () => {
  test("keeps same-origin paths, query and hash", () => {
    expect(check("/b/abc/campaigns?tab=sent#top")).toBe("/b/abc/campaigns?tab=sent#top")
    expect(check("/")).toBe("/")
  })

  test("falls back for empty or non-path values", () => {
    expect(check(null)).toBe("/")
    expect(check("")).toBe("/")
    expect(check("brands")).toBe("/")
    expect(check("https://evil.com")).toBe("/")
    expect(check("javascript:alert(1)")).toBe("/")
  })

  test("rejects protocol-relative and backslash tricks", () => {
    expect(check("//evil.com")).toBe("/")
    expect(check("/\\evil.com")).toBe("/")
    expect(check("/\\/evil.com")).toBe("/")
    expect(check("\\\\evil.com")).toBe("/")
  })

  test("rejects control characters browsers would strip", () => {
    expect(check("/\t/evil.com")).toBe("/")
    expect(check("/\n/evil.com")).toBe("/")
    expect(check("/\r/evil.com")).toBe("/")
    expect(check("/\u0000/evil.com")).toBe("/")
  })

  test("normalizes dot segments without leaving the origin", () => {
    expect(check("/../../etc")).toBe("/etc")
    expect(check("/./brands")).toBe("/brands")
  })
})
