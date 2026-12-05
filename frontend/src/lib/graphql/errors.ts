/** `extensions.code` values the backend emits (see schema.graphql header). */
export type ErrorCode =
  | "UNAUTHENTICATED"
  | "FORBIDDEN"
  | "NOT_FOUND"
  | "VALIDATION"
  | "CONFLICT"
  | "RATE_LIMITED"
  | "INTERNAL"
  | "NETWORK"

export interface GraphQLErrorItem {
  message: string
  path?: (string | number)[]
  extensions?: {
    code?: string
    field?: string
    retryAfter?: number
    [key: string]: unknown
  }
}

export class GraphQLRequestError extends Error {
  readonly errors: GraphQLErrorItem[]
  readonly status: number

  constructor(errors: GraphQLErrorItem[], status = 200) {
    super(errors[0]?.message ?? "Request failed")
    this.name = "GraphQLRequestError"
    this.errors = errors
    this.status = status
  }

  get code(): ErrorCode {
    const code = this.errors[0]?.extensions?.code
    if (code) return code as ErrorCode
    if (this.status === 401) return "UNAUTHENTICATED"
    if (this.status === 403) return "FORBIDDEN"
    if (this.status === 429) return "RATE_LIMITED"
    if (this.status === 0) return "NETWORK"
    return "INTERNAL"
  }

  /** Validation errors keyed by input field name. */
  get fieldErrors(): Record<string, string> {
    const out: Record<string, string> = {}
    for (const e of this.errors) {
      const field = e.extensions?.field
      if (e.extensions?.code === "VALIDATION" && typeof field === "string") {
        out[field] = e.message
      }
    }
    return out
  }
}

/** Normalize anything thrown by graphql-request into a GraphQLRequestError. */
export function toRequestError(error: unknown): unknown {
  if (error instanceof GraphQLRequestError) return error
  const maybe = error as { response?: { errors?: GraphQLErrorItem[]; status?: number } } | null
  if (maybe && typeof maybe === "object" && maybe.response) {
    const errors = maybe.response.errors?.length
      ? maybe.response.errors
      : [{ message: `Request failed (${maybe.response.status ?? 0})` }]
    return new GraphQLRequestError(errors, maybe.response.status ?? 200)
  }
  if (error instanceof TypeError) {
    return new GraphQLRequestError([{ message: error.message }], 0)
  }
  return error
}

export function errorCode(error: unknown): ErrorCode | undefined {
  return error instanceof GraphQLRequestError ? error.code : undefined
}

/** A human friendly message for toasts and alerts. */
export function errorMessage(error: unknown): string {
  if (error instanceof GraphQLRequestError) {
    switch (error.code) {
      case "UNAUTHENTICATED":
        return "Your session has expired. Please sign in again."
      case "FORBIDDEN":
        return "You don't have permission to do that."
      case "NOT_FOUND":
        return "We couldn't find what you were looking for."
      case "RATE_LIMITED": {
        const retry = error.errors[0]?.extensions?.retryAfter
        return retry
          ? `Too many attempts. Try again in ${retry} seconds.`
          : "Too many attempts. Please wait and try again."
      }
      case "NETWORK":
        return "Can't reach the server. Check your connection."
      default:
        return error.message
    }
  }
  if (error instanceof Error) return error.message
  return "Something went wrong."
}
