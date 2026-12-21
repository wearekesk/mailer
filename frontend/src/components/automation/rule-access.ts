import type { SchemaRuleTrigger } from "@/gql/sdk"

/**
 * Whether the rule dialog may open for a rule. A FORM_SUBMITTED rule's form
 * is hidden from viewers without forms:read, and saving would send no form
 * and widen the rule to every form, so they can't edit it.
 */
export function canEditRule(trigger: SchemaRuleTrigger, canReadForms: boolean): boolean {
  return trigger !== "FORM_SUBMITTED" || canReadForms
}
