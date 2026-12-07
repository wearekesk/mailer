"use client"

import * as React from "react"
import { RefreshCwIcon } from "lucide-react"

import { Button } from "@/components/ui/button"
import { Field, FieldContent, FieldDescription, FieldGroup, FieldLabel } from "@/components/ui/field"
import { Skeleton } from "@/components/ui/skeleton"
import { Switch } from "@/components/ui/switch"
import { Textarea } from "@/components/ui/textarea"
import { useSdkQuery } from "@/lib/graphql/hooks"
import { sdk } from "@/lib/graphql/sdk"
import type { EmailFormat } from "./email-format"
import { MergeTagTextarea, useMergeTagOptions } from "./merge-tag-picker"

/** Content as sent to campaign/template/autoresponder content mutations. */
export interface ContentSaveInput {
  templateJson: unknown
  html: string
  /** `null` = let the backend generate it from the HTML (`BOTH`). */
  plainText: string | null
  format: EmailFormat
}

const norm = (s: string | null | undefined) => (s ?? "").replace(/\s+/g, " ").trim()

type Mode = "auto" | "manual"

/**
 * Body format and plain-text state shared by the campaign, template and
 * autoresponder editors. Under `BOTH`, auto mode sends `plainText: null` so
 * the backend (html2text) generates it; manual mode sends the sender-written
 * text. `PLAIN` is always manual: the text is the whole email.
 */
export function usePlainTextContent({
  templateJson,
  html,
  plainText,
  format: initialFormat,
  save: saveContent,
}: {
  templateJson: unknown
  html: string | null | undefined
  plainText: string | null | undefined
  format: EmailFormat
  save: (content: ContentSaveInput) => Promise<void>
}) {
  const latest = React.useRef({ templateJson, html: html ?? "" })
  const [format, setFormatState] = React.useState<EmailFormat>(initialFormat)
  const formatRef = React.useRef(initialFormat)
  const save = React.useCallback(
    (content: Omit<ContentSaveInput, "format">) => saveContent({ ...content, format: formatRef.current }),
    [saveContent]
  )
  const [choice, setChoice] = React.useState<Mode | null>(norm(plainText) ? null : "auto")
  const [text, setText] = React.useState(plainText ?? "")
  const [switching, setSwitching] = React.useState(false)
  // The stored text the auto/manual check compares against (updated by restores).
  const [storedText, setStoredText] = React.useState<string | null | undefined>(plainText)
  const [previewHtml, setPreviewHtml] = React.useState(html ?? "")

  const preview = useSdkQuery(
    "PlainTextFromHtml",
    { html: previewHtml },
    { enabled: previewHtml.trim().length > 0, staleTime: Infinity }
  )
  const generated = previewHtml.trim() ? preview.data?.plainTextFromHtml : ""

  // Initial mode: auto when the stored text equals what the backend generates from the stored HTML.
  const mode: Mode | "loading" =
    format === "PLAIN"
      ? "manual"
      : (choice ??
    (!previewHtml.trim()
      ? "manual"
      : generated === undefined
        ? "loading"
        : norm(generated) === norm(storedText)
          ? "auto"
          : "manual"))

  const state = React.useRef({ mode, text })
  React.useEffect(() => {
    state.current = { mode, text }
  })

  // Hand-written text waiting to be saved (debounced), and whether it is dirty.
  const timer = React.useRef<ReturnType<typeof setTimeout> | null>(null)
  const pendingText = React.useRef<string | null>(null)
  const [textDirty, setTextDirty] = React.useState(false)

  /** Hand to the email editor's `onSave`. */
  const onDesignSave = React.useCallback(
    async (content: { templateJson: unknown; html: string }) => {
      latest.current = content
      const auto = state.current.mode === "auto"
      // The design save carries the current text too, so nothing is left pending.
      const sentText = state.current.text
      if (!auto && timer.current) clearTimeout(timer.current)
      await save({ ...content, plainText: auto ? null : sentText })
      if (!auto && (pendingText.current === null || pendingText.current === sentText)) {
        pendingText.current = null
        setTextDirty(false)
      }
      if (auto) setPreviewHtml(content.html)
    },
    [save]
  )

  const flush = React.useCallback(async () => {
    if (timer.current) clearTimeout(timer.current)
    timer.current = null
    const value = pendingText.current
    if (value === null) return
    await save({ ...latest.current, plainText: value })
    // Only clear when nothing was typed while saving.
    if (pendingText.current === value) {
      pendingText.current = null
      setTextDirty(false)
    }
  }, [save])

  // Leaving the page (or the tab) saves what was typed.
  const flushRef = React.useRef(flush)
  React.useEffect(() => {
    flushRef.current = flush
  })
  React.useEffect(() => () => void flushRef.current().catch(() => undefined), [])

  const editText = React.useCallback(
    (value: string) => {
      setText(value)
      pendingText.current = value
      setTextDirty(true)
      if (timer.current) clearTimeout(timer.current)
      timer.current = setTimeout(() => {
        // Errors are surfaced by the page's save handler; the text stays dirty for a retry.
        void flush().catch(() => undefined)
      }, 800)
    },
    [flush]
  )

  const regenerate = React.useCallback(async () => {
    if (timer.current) clearTimeout(timer.current)
    pendingText.current = null
    setTextDirty(false)
    setChoice("auto")
    setPreviewHtml(latest.current.html)
    await save({ ...latest.current, plainText: null })
  }, [save])

  const setAuto = React.useCallback(
    (auto: boolean) => {
      if (auto) {
        void regenerate().catch(() => undefined)
      } else {
        // Start editing from what is currently generated.
        if (generated) setText(generated)
        setChoice("manual")
      }
    },
    [generated, regenerate]
  )

  /** Replace the design wholesale (e.g. HTML import) and regenerate the plain text. */
  const replaceDesign = React.useCallback(
    async (content: { templateJson: unknown; html: string }) => {
      latest.current = content
      if (formatRef.current === "PLAIN") {
        await save({ ...content, plainText: state.current.text })
        return
      }
      await regenerate()
    },
    [regenerate, save]
  )

  /** Text generated from the latest saved design ("" without one). */
  const textFromDesign = React.useCallback(async () => {
    const h = latest.current.html
    if (!h.trim()) return ""
    return (await sdk().PlainTextFromHtml({ html: h })).plainTextFromHtml
  }, [])

  /**
   * Switch the body format and save. Switching to text only with no text yet
   * starts from the design; returns whether it did.
   */
  const setFormat = React.useCallback(
    async (next: EmailFormat) => {
      // The text area is read-only while switching, so nothing typed is lost.
      setSwitching(true)
      try {
        if (timer.current) clearTimeout(timer.current)
        const cur = state.current
        const keepManual = next === "PLAIN" || cur.mode !== "auto"
        // Auto text comes from the design as saved now, not a render-time preview.
        let text = cur.mode === "auto" ? (keepManual ? await textFromDesign() : "") : cur.text
        let fromDesign = false
        if (next === "PLAIN" && !text.trim()) {
          text = await textFromDesign()
          fromDesign = !!text.trim()
        }
        const previous = formatRef.current
        formatRef.current = next
        try {
          await save({ ...latest.current, plainText: keepManual ? text : null })
        } catch (error) {
          // Nothing changed on the server: keep the old format and any pending text.
          formatRef.current = previous
          throw error
        }
        setFormatState(next)
        if (keepManual) {
          setText(text)
          setChoice("manual")
        }
        // The save carried the text, so nothing is pending any more.
        if (pendingText.current === null || pendingText.current === text) {
          pendingText.current = null
          setTextDirty(false)
        }
        return { fromDesign }
      } finally {
        setSwitching(false)
      }
    },
    [save, textFromDesign]
  )

  /** Take over a restored version's format and text (already saved by the server). */
  const adoptRestored = React.useCallback(
    (v: { format: EmailFormat; plainText: string | null; html: string | null; templateJson: unknown }) => {
      if (timer.current) clearTimeout(timer.current)
      pendingText.current = null
      setTextDirty(false)
      // Later saves (text edits, format switches) must carry the restored design.
      latest.current = { templateJson: v.templateJson, html: v.html ?? "" }
      formatRef.current = v.format
      setFormatState(v.format)
      setText(v.plainText ?? "")
      setStoredText(v.plainText)
      // Under BOTH, re-derive auto vs manual from the restored text.
      setChoice(v.format === "PLAIN" ? "manual" : null)
      setPreviewHtml(v.html ?? "")
    },
    []
  )

  /** Replace the hand-written text with text generated from the design. */
  const fillFromDesign = React.useCallback(async () => {
    const t = await textFromDesign()
    if (t.trim()) editText(t)
  }, [editText, textFromDesign])

  return {
    format,
    setFormat,
    /** A format switch is saving. */
    switching,
    adoptRestored,
    fillFromDesign,
    /** A design has been saved (text can be generated from it). */
    hasDesign: () => latest.current.html.trim().length > 0,
    mode,
    text,
    generated,
    previewLoading: preview.isFetching,
    editText,
    setAuto,
    regenerate,
    onDesignSave,
    replaceDesign,
    /** Hand-written plain text not saved yet. */
    dirty: textDirty,
    /** Save pending hand-written text now. */
    flush,
  }
}

export type PlainTextState = ReturnType<typeof usePlainTextContent>

/** "Plain text" tab body. */
export function PlainTextPanel({
  state,
  brandId,
  listId,
}: {
  state: PlainTextState
  brandId: string
  listId?: string | null
}) {
  const tags = useMergeTagOptions(brandId, listId)
  const auto = state.mode === "auto"

  if (state.format === "PLAIN") {
    return (
      <div className="mx-auto flex w-full max-w-3xl flex-col gap-4 p-4 md:p-6">
        <FieldGroup>
          <Field>
            <FieldLabel htmlFor="plain-text-body">Email text</FieldLabel>
            <MergeTagTextarea
              id="plain-text-body"
              value={state.text}
              onValueChange={state.editText}
              readOnly={state.switching}
              tags={tags}
              placeholder="Write your email…"
              className="min-h-[28rem] font-mono text-sm"
              actions={
                state.hasDesign() ? (
                  <Button
                    variant="ghost"
                    size="xs"
                    type="button"
                    onClick={() => void state.fillFromDesign().catch(() => undefined)}
                  >
                    <RefreshCwIcon data-icon="inline-start" />
                    Replace with text from design
                  </Button>
                ) : undefined
              }
            />
            <FieldDescription>
              This is the whole email, sent as plain text. Links are click-tracked; opens can&apos;t be tracked.
              Saved automatically as you type.
            </FieldDescription>
          </Field>
        </FieldGroup>
      </div>
    )
  }

  return (
    <div className="mx-auto flex w-full max-w-3xl flex-col gap-4 p-4 md:p-6">
      <FieldGroup>
        <Field orientation="horizontal">
          <FieldContent>
            <FieldLabel htmlFor="plain-text-auto">Generate automatically from HTML</FieldLabel>
            <FieldDescription>
              Shown by email clients that don&apos;t render HTML. Turn off to write your own version.
            </FieldDescription>
          </FieldContent>
          <Switch
            id="plain-text-auto"
            checked={auto}
            disabled={state.mode === "loading"}
            onCheckedChange={(checked) => state.setAuto(checked)}
          />
        </Field>
        <Field>
          <FieldLabel htmlFor="plain-text-body">Plain-text version</FieldLabel>
          {state.mode === "loading" || (auto && state.generated === undefined) ? (
            <Skeleton className="h-96" />
          ) : auto ? (
            <Textarea
              id="plain-text-body"
              readOnly
              value={state.generated ?? ""}
              placeholder="Design the email to generate its plain-text version."
              className="min-h-96 font-mono text-xs"
            />
          ) : (
            <MergeTagTextarea
              id="plain-text-body"
              value={state.text}
              onValueChange={state.editText}
              tags={tags}
              className="min-h-96 font-mono text-xs"
              actions={
                <Button variant="ghost" size="xs" type="button" onClick={() => void state.regenerate().catch(() => undefined)}>
                  <RefreshCwIcon data-icon="inline-start" />
                  Regenerate from HTML
                </Button>
              }
            />
          )}
          <FieldDescription>
            {auto
              ? state.previewLoading
                ? "Refreshing from the latest saved design…"
                : "Refreshed from the HTML after every save."
              : "Saved automatically as you type. Personalization tags work here too."}
          </FieldDescription>
        </Field>
      </FieldGroup>
    </div>
  )
}
