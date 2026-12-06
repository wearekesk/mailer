"use client"

import * as React from "react"
import { RefreshCwIcon } from "lucide-react"

import { Button } from "@/components/ui/button"
import { Field, FieldContent, FieldDescription, FieldGroup, FieldLabel } from "@/components/ui/field"
import { Skeleton } from "@/components/ui/skeleton"
import { Switch } from "@/components/ui/switch"
import { Textarea } from "@/components/ui/textarea"
import { useSdkQuery } from "@/lib/graphql/hooks"
import { MergeTagTextarea, useMergeTagOptions } from "./merge-tag-picker"

/** Content as sent to campaign/template/autoresponder content mutations. */
export interface ContentSaveInput {
  templateJson: unknown
  html: string
  /** `null` = let the backend generate it from the HTML. */
  plainText: string | null
}

const norm = (s: string | null | undefined) => (s ?? "").replace(/\s+/g, " ").trim()

type Mode = "auto" | "manual"

/**
 * Plain-text alternative state shared by the campaign, template and
 * autoresponder editors. Auto mode sends `plainText: null` so the backend
 * (html2text) generates it; manual mode sends the sender-written text.
 */
export function usePlainTextContent({
  templateJson,
  html,
  plainText,
  save,
}: {
  templateJson: unknown
  html: string | null | undefined
  plainText: string | null | undefined
  save: (content: ContentSaveInput) => Promise<void>
}) {
  const latest = React.useRef({ templateJson, html: html ?? "" })
  const [choice, setChoice] = React.useState<Mode | null>(norm(plainText) ? null : "auto")
  const [text, setText] = React.useState(plainText ?? "")
  const [previewHtml, setPreviewHtml] = React.useState(html ?? "")

  const preview = useSdkQuery(
    "PlainTextFromHtml",
    { html: previewHtml },
    { enabled: previewHtml.trim().length > 0, staleTime: Infinity }
  )
  const generated = previewHtml.trim() ? preview.data?.plainTextFromHtml : ""

  // Initial mode: auto when the stored text equals what the backend generates from the stored HTML.
  const mode: Mode | "loading" =
    choice ??
    (!previewHtml.trim()
      ? "manual"
      : generated === undefined
        ? "loading"
        : norm(generated) === norm(plainText)
          ? "auto"
          : "manual")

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
      await regenerate()
    },
    [regenerate]
  )

  return {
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
