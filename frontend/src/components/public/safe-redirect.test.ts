import { expect, test } from "bun:test"

import { safeRedirectUrl } from "./safe-redirect"

test("only http(s) redirects are followed", () => {
  expect(safeRedirectUrl("https://example.com/thanks")).toBe("https://example.com/thanks")
  expect(safeRedirectUrl("http://example.com/")).toBe("http://example.com/")
  expect(safeRedirectUrl("javascript:alert(1)")).toBeNull()
  expect(safeRedirectUrl("data:text/html,hi")).toBeNull()
  expect(safeRedirectUrl("vbscript:x")).toBeNull()
  expect(safeRedirectUrl("")).toBeNull()
  expect(safeRedirectUrl(null)).toBeNull()
})
