import type { SchemaScope } from "@/gql/sdk"

export type Scope = SchemaScope
type Level = "READ" | "WRITE" | "SEND"

export interface ScopeArea {
  key: string
  label: string
  description: string
  levels: Level[]
}

/** Rows of the scope matrix, in display order. */
export const SCOPE_AREAS: ScopeArea[] = [
  { key: "BRANDS", label: "Brands", description: "Brand settings and sending", levels: ["READ", "WRITE"] },
  { key: "LISTS", label: "Lists", description: "Lists, custom fields, signup forms", levels: ["READ", "WRITE"] },
  { key: "SUBSCRIBERS", label: "Subscribers", description: "Subscribers and imports", levels: ["READ", "WRITE"] },
  { key: "FORMS", label: "Forms", description: "Forms and their submissions", levels: ["READ", "WRITE"] },
  { key: "SEGMENTS", label: "Segments", description: "Audience segments", levels: ["READ", "WRITE"] },
  { key: "CAMPAIGNS", label: "Campaigns", description: "Drafts, scheduling, sending", levels: ["READ", "WRITE", "SEND"] },
  { key: "TEMPLATES", label: "Templates", description: "Email templates", levels: ["READ", "WRITE"] },
  { key: "AUTORESPONDERS", label: "Autoresponders", description: "Email sequences", levels: ["READ", "WRITE"] },
  { key: "RULES", label: "Automation rules", description: "Notifications and webhooks", levels: ["READ", "WRITE"] },
  { key: "DELIVERABILITY", label: "Deliverability", description: "Suppression and blocked domains", levels: ["READ", "WRITE"] },
  { key: "REPORTS", label: "Reports", description: "Campaign analytics and exports", levels: ["READ", "WRITE"] },
  { key: "TEAM", label: "Team", description: "Team members and their access", levels: ["READ", "WRITE"] },
  { key: "MEDIA", label: "Media", description: "Uploaded images and files", levels: ["READ", "WRITE"] },
]

export const scopeOf = (area: string, level: Level) => `${area}_${level}` as Scope

export const ALL_SCOPES: Scope[] = SCOPE_AREAS.flatMap((a) => a.levels.map((l) => scopeOf(a.key, l)))

const rw = (...areas: string[]) => areas.flatMap((a) => [scopeOf(a, "READ"), scopeOf(a, "WRITE")])
const r = (...areas: string[]) => areas.map((a) => scopeOf(a, "READ"))

export const SCOPE_PRESETS: { label: string; scopes: Scope[] }[] = [
  { label: "Full access", scopes: ALL_SCOPES },
  { label: "Read only", scopes: r(...SCOPE_AREAS.map((a) => a.key)) },
  {
    label: "Campaigns only",
    scopes: [...rw("CAMPAIGNS", "TEMPLATES", "MEDIA"), "CAMPAIGNS_SEND", ...r("LISTS", "SEGMENTS", "REPORTS")],
  },
  { label: "Lists only", scopes: rw("LISTS", "SUBSCRIBERS", "SEGMENTS", "FORMS") },
  { label: "Form submissions", scopes: rw("FORMS") },
  { label: "Templates only", scopes: rw("TEMPLATES", "MEDIA") },
]

/** Write and send imply read; dropping read drops the rest of the area. */
export function toggleScope(current: Scope[], scope: Scope, on: boolean): Scope[] {
  const set = new Set(current)
  const [area, level] = [scope.slice(0, scope.lastIndexOf("_")), scope.slice(scope.lastIndexOf("_") + 1)]
  if (on) {
    set.add(scope)
    if (level !== "READ") set.add(scopeOf(area, "READ"))
  } else {
    set.delete(scope)
    if (level === "READ") {
      set.delete(scopeOf(area, "WRITE"))
      set.delete(scopeOf(area, "SEND"))
    }
  }
  return ALL_SCOPES.filter((s) => set.has(s))
}

/** Short human summary, e.g. "Full access", "Read only" or "Campaigns (send), Lists (read)". */
export function summarizeScopes(scopes: Scope[]): string {
  const set = new Set(scopes)
  if (ALL_SCOPES.every((s) => set.has(s))) return "Full access"
  const parts = SCOPE_AREAS.flatMap((a) => {
    if (a.levels.includes("SEND") && set.has(scopeOf(a.key, "SEND"))) return [`${a.label} (send)`]
    if (set.has(scopeOf(a.key, "WRITE"))) return [`${a.label} (write)`]
    if (set.has(scopeOf(a.key, "READ"))) return [`${a.label} (read)`]
    return []
  })
  if (!parts.length) return "No access"
  if (parts.every((p) => p.endsWith("(read)")) && parts.length === SCOPE_AREAS.length) return "Read only"
  return parts.join(", ")
}
