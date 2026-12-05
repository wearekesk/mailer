/**
 * GraphQL multipart request spec support for graphql-request.
 *
 * graphql-request calls `jsonSerializer.stringify(body)` and only sets a JSON
 * content-type when the result is a string, so returning `FormData` when the
 * variables contain a File turns any generated SDK call into a spec-compliant
 * upload (`operations` + `map` + files). The backend reads it with the
 * async-graphql `Upload` scalar.
 */
type JsonSerializer = { stringify: (obj: unknown) => string; parse: (text: string) => unknown }

function isFile(value: unknown): value is Blob {
  return typeof Blob !== "undefined" && value instanceof Blob
}

function extractFiles(value: unknown, path: string, files: Map<Blob, string[]>): unknown {
  if (isFile(value)) {
    files.set(value, [...(files.get(value) ?? []), path])
    return null
  }
  if (Array.isArray(value)) return value.map((v, i) => extractFiles(v, `${path}.${i}`, files))
  if (value && typeof value === "object") {
    return Object.fromEntries(
      Object.entries(value).map(([k, v]) => [k, extractFiles(v, `${path}.${k}`, files)])
    )
  }
  return value
}

export const multipartSerializer: JsonSerializer = {
  parse: (text) => JSON.parse(text),
  stringify: (body) => {
    const files = new Map<Blob, string[]>()
    const operations = extractFiles(body, "", files) as Record<string, unknown>
    if (files.size === 0) return JSON.stringify(body)
    // Paths were built from the body root ("" prefix); strip the leading dot.
    const entries = Array.from(files.entries())
    const map = Object.fromEntries(entries.map(([, paths], i) => [String(i), paths.map((p) => p.slice(1))]))
    const form = new FormData()
    form.append("operations", JSON.stringify(operations))
    form.append("map", JSON.stringify(map))
    entries.forEach(([file], i) => form.append(String(i), file, file instanceof File ? file.name : `upload-${i}`))
    return form as unknown as string
  },
}
