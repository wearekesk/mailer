import type { TemplaticalEditorConfig } from "@templatical/editor"

import type { PersonalizationFieldsFragment } from "@/gql/sdk"

type Config = TemplaticalEditorConfig
type MergeTag = NonNullable<NonNullable<Config["mergeTags"]>["tags"]>[number]

export type Personalization = PersonalizationFieldsFragment

const opt = (v: string | null | undefined) => v ?? undefined

/** Backend personalization (Liquid) → Templatical `mergeTags`. */
export function toMergeTagsConfig(p: Personalization): NonNullable<Config["mergeTags"]> {
  return {
    // The backend renders Liquid (`p.syntax` is "liquid").
    syntax: "liquid",
    tags: toMergeTags(p),
  }
}

export function toMergeTags(p: Personalization): MergeTag[] {
  return p.mergeTags.map((t) => ({
    label: t.label,
    value: t.value,
    group: opt(t.group),
    sample: opt(t.sample),
    description: opt(t.description),
  }))
}

/** Logic defs with a closing tag become wrapping pairs; the rest are standalone tags. */
export function toLogicTagsConfig(p: Personalization): NonNullable<Config["logicTags"]> {
  return {
    pairs: p.logicTags
      .filter((t) => t.close.trim())
      .map((t) => ({
        label: t.label,
        before: t.open,
        after: t.close,
        group: opt(t.group),
        description: opt(t.description),
      })),
    tags: p.logicTags
      .filter((t) => !t.close.trim())
      .map((t) => ({ label: t.label, value: t.open, group: opt(t.group), description: opt(t.description) })),
  }
}

export function toDisplayConditionsConfig(p: Personalization): NonNullable<Config["displayConditions"]> {
  return {
    conditions: p.displayConditions.map((c) => ({
      label: c.label,
      before: c.before,
      after: c.after,
      group: opt(c.group),
      description: opt(c.description),
    })),
    allowCustom: true,
  }
}
