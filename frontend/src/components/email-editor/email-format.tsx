import { AlignLeftIcon, CodeIcon, LayersIcon } from "lucide-react"

import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import type { SchemaEmailFormat } from "@/gql/sdk"

export type EmailFormat = SchemaEmailFormat

export const EMAIL_FORMAT_LABELS: Record<EmailFormat, string> = {
  BOTH: "HTML + text",
  HTML: "HTML only",
  PLAIN: "Text only",
}

/** Whether the body the format sends has content. */
export function hasEmailBody(
  format: EmailFormat,
  html: string | null | undefined,
  plainText: string | null | undefined
) {
  return format === "PLAIN" ? !!plainText?.trim() : !!html?.trim()
}

/** The body text checks (unsubscribe link, preview) should read. */
export function sentContent(
  format: EmailFormat,
  html: string | null | undefined,
  plainText: string | null | undefined,
  templateJson?: unknown
) {
  const parts: string[] = []
  if (format !== "PLAIN") {
    parts.push(html ?? "")
    if (templateJson) parts.push(JSON.stringify(templateJson))
  }
  if (format !== "HTML") parts.push(plainText ?? "")
  return parts.join("\n")
}

/** HTML + text / HTML only / Text only switch for an email's body. */
export function EmailFormatToggle({
  value,
  onChange,
  disabled,
}: {
  value: EmailFormat
  onChange: (format: EmailFormat) => void
  disabled?: boolean
}) {
  return (
    <ToggleGroup
      aria-label="Email format"
      variant="outline"
      size="sm"
      spacing={0}
      value={[value]}
      disabled={disabled}
      onValueChange={(v) => v[0] && v[0] !== value && onChange(v[0] as EmailFormat)}
    >
      <ToggleGroupItem value="BOTH" title="HTML with a plain-text alternative; the email app picks">
        <LayersIcon />
        {EMAIL_FORMAT_LABELS.BOTH}
      </ToggleGroupItem>
      <ToggleGroupItem value="HTML" title="Only the designed HTML is sent">
        <CodeIcon />
        {EMAIL_FORMAT_LABELS.HTML}
      </ToggleGroupItem>
      <ToggleGroupItem value="PLAIN" title="Only plain text is sent; opens can't be tracked">
        <AlignLeftIcon />
        {EMAIL_FORMAT_LABELS.PLAIN}
      </ToggleGroupItem>
    </ToggleGroup>
  )
}
