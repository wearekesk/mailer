const numberFormat = new Intl.NumberFormat()
const compactFormat = new Intl.NumberFormat(undefined, { notation: "compact", maximumFractionDigits: 1 })
const percentFormat = new Intl.NumberFormat(undefined, { style: "percent", maximumFractionDigits: 1 })

export function formatNumber(value: number | null | undefined): string {
  return numberFormat.format(value ?? 0)
}

export function formatCompact(value: number | null | undefined): string {
  return compactFormat.format(value ?? 0)
}

/** `value` is a ratio 0..1. */
export function formatPercent(value: number | null | undefined): string {
  return percentFormat.format(value ?? 0)
}

export function ratio(part: number, total: number): number {
  return total > 0 ? part / total : 0
}

export function formatDateTime(iso: string | null | undefined, timeZone?: string): string {
  if (!iso) return "—"
  const date = new Date(iso)
  if (Number.isNaN(date.getTime())) return "—"
  return date.toLocaleString(undefined, {
    dateStyle: "medium",
    timeStyle: "short",
    timeZone,
  })
}

export function formatDate(iso: string | null | undefined): string {
  if (!iso) return "—"
  const date = new Date(iso)
  if (Number.isNaN(date.getTime())) return "—"
  return date.toLocaleDateString(undefined, { dateStyle: "medium" })
}

const relative = new Intl.RelativeTimeFormat(undefined, { numeric: "auto" })

export function formatRelative(iso: string | null | undefined): string {
  if (!iso) return "—"
  const date = new Date(iso)
  const diff = (date.getTime() - Date.now()) / 1000
  const abs = Math.abs(diff)
  if (abs < 60) return relative.format(Math.round(diff), "second")
  if (abs < 3600) return relative.format(Math.round(diff / 60), "minute")
  if (abs < 86400) return relative.format(Math.round(diff / 3600), "hour")
  if (abs < 86400 * 30) return relative.format(Math.round(diff / 86400), "day")
  return formatDate(iso)
}

export function formatBytes(bytes: number | null | undefined): string {
  const b = bytes ?? 0
  if (b < 1024) return `${b} B`
  if (b < 1024 * 1024) return `${(b / 1024).toFixed(1)} KB`
  return `${(b / 1024 / 1024).toFixed(1)} MB`
}

export function initials(name: string | null | undefined, fallback = "?"): string {
  const parts = (name ?? "").trim().split(/\s+/).filter(Boolean)
  if (!parts.length) return fallback
  return parts
    .slice(0, 2)
    .map((p) => p[0]?.toUpperCase())
    .join("")
}

const pluralRules = new Intl.PluralRules()

/** "1 recipient", "2 recipients", "1 person", "3 people". */
export function formatCount(value: number | null | undefined, one: string, other: string = `${one}s`): string {
  const n = value ?? 0
  return `${numberFormat.format(n)} ${pluralRules.select(n) === "one" ? one : other}`
}
