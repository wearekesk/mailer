import type { TemplaticalEditorConfig } from "@templatical/editor"

type MergeTagsConfig = NonNullable<TemplaticalEditorConfig["mergeTags"]>
type MergeTag = NonNullable<MergeTagsConfig["tags"]>[number]

/**
 * Mailer's personalization syntax (backend/src/services/personalization.rs):
 * `[Name]`, `[Email]`, `[Custom field]`, `[Name, fallback=friend]`,
 * `[unsubscribe]`, `[webversion]`, `[preferences]`, `[currentday]`…
 * There is no logic-tag syntax, so `logic` never matches.
 */
export const MERGE_TAG_SYNTAX: NonNullable<MergeTagsConfig["syntax"]> = {
  value: /\[[A-Za-z][A-Za-z0-9 _-]*(?:,\s*fallback=[^\]]*)?\]/g,
  logic: /(?!)/g,
  opener: "[",
  closer: "]",
}

/** Built-ins; list pages replace these with `list.mergeTags` (adds custom fields). */
export const BUILTIN_MERGE_TAGS: MergeTag[] = [
  { label: "Name", value: "[Name]", group: "Subscriber", sample: "Ada Lovelace" },
  { label: "Name (fallback)", value: "[Name, fallback=there]", group: "Subscriber", sample: "Ada" },
  { label: "Email", value: "[Email]", group: "Subscriber", sample: "ada@example.com" },
  { label: "Unsubscribe link", value: "[unsubscribe]", group: "Links", description: "One-click unsubscribe URL" },
  { label: "Web version link", value: "[webversion]", group: "Links", description: "View in browser URL" },
  { label: "Preferences link", value: "[preferences]", group: "Links", description: "Manage subscriptions URL" },
  { label: "Current day", value: "[currentday]", group: "Date", sample: "Monday" },
  { label: "Current day number", value: "[currentdaynumber]", group: "Date", sample: "07" },
  { label: "Current month", value: "[currentmonth]", group: "Date", sample: "December" },
  { label: "Current month number", value: "[currentmonthnumber]", group: "Date", sample: "12" },
  { label: "Current year", value: "[currentyear]", group: "Date", sample: "2026" },
]
