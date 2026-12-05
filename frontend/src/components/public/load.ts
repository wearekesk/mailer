import "server-only"

import { errorCode } from "@/lib/graphql/errors"

/** Run a public server query; NOT_FOUND/VALIDATION become `null` (invalid link). */
export async function loadPublic<T>(fn: () => Promise<T>): Promise<T | null> {
  try {
    return await fn()
  } catch (error) {
    const code = errorCode(error)
    if (code === "NOT_FOUND" || code === "VALIDATION") return null
    throw error
  }
}
