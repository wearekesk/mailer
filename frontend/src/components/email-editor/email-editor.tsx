"use client"

import * as React from "react"
import { useTheme } from "next-themes"
import {
  init,
  type TemplateContent,
  type TemplaticalEditor,
  type TemplaticalEditorConfig,
} from "@templatical/editor"
import "@templatical/editor/style.css"
import { convertHtmlTemplate } from "@templatical/import-html"

import { sdk } from "@/lib/graphql/sdk"
import { cn } from "@/lib/utils"
import { BUILTIN_MERGE_TAGS, MERGE_TAG_SYNTAX } from "./merge-tags"
import { htmlToPlainText } from "./plain-text"

export { htmlToPlainText }

type MergeTag = NonNullable<NonNullable<TemplaticalEditorConfig["mergeTags"]>["tags"]>[number]

/** What the host stores: editor JSON + compiled, sendable HTML. */
export interface EmailContent {
  templateJson: TemplateContent
  html: string
  plainText: string
}

export interface EmailEditorHandle {
  /** Current content compiled to HTML (MJML compiled by the backend). */
  getContent: () => Promise<EmailContent>
}

export interface EmailEditorProps {
  brandId: string
  /** Stored editor JSON. Preferred over `legacyHtml`. */
  templateJson?: unknown
  /** HTML-only legacy content, converted with @templatical/import-html. */
  legacyHtml?: string | null
  /** Supplies list-specific merge tags (custom fields). */
  listId?: string | null
  /** Called (debounced by the editor) with JSON + compiled HTML. */
  onSave?: (content: EmailContent) => Promise<void> | void
  onDirtyChange?: (dirty: boolean) => void
  onError?: (error: Error) => void
  /** Test email context. */
  testEmail?: {
    subject: string
    defaultRecipient?: string
    campaignId?: string
    aresEmailId?: string
    fromName?: string | null
    fromEmail?: string | null
  }
  className?: string
}

function initialContent(templateJson: unknown, legacyHtml?: string | null): TemplateContent | undefined {
  if (templateJson && typeof templateJson === "object") return templateJson as TemplateContent
  if (legacyHtml && legacyHtml.trim()) {
    // Legacy campaigns stored only HTML: convert once; HTML-fallback blocks keep anything unmapped.
    return convertHtmlTemplate(legacyHtml).content
  }
  return undefined
}

/**
 * Templatical editor mount. Client-only: import it through
 * `email-editor-lazy.tsx` (next/dynamic, ssr: false). The container must
 * have a definite height and must not sit inside a Dialog/Sheet or any
 * transformed / overflow-hidden ancestor.
 */
export const EmailEditor = React.forwardRef<EmailEditorHandle, EmailEditorProps>(function EmailEditor(
  { brandId, templateJson, legacyHtml, listId, onSave, onDirtyChange, onError, testEmail, className },
  ref
) {
  const containerRef = React.useRef<HTMLDivElement>(null)
  const editorRef = React.useRef<TemplaticalEditor | null>(null)
  const { resolvedTheme } = useTheme()
  const mergeTagsRef = React.useRef<MergeTag[] | null>(null)

  // Latest callbacks without re-initialising the editor.
  const latest = React.useRef({ onSave, onDirtyChange, onError, testEmail, brandId })
  React.useEffect(() => {
    latest.current = { onSave, onDirtyChange, onError, testEmail, brandId }
  })

  const compile = React.useCallback(async (editor: TemplaticalEditor): Promise<EmailContent> => {
    const html = await editor.toHtml()
    return { templateJson: editor.getContent(), html, plainText: htmlToPlainText(html) }
  }, [])

  React.useImperativeHandle(ref, () => ({
    getContent: async () => {
      const editor = editorRef.current
      if (!editor) throw new Error("Editor is not ready")
      return compile(editor)
    },
  }))

  // Mount once per document (brand/initial content identity).
  const initial = React.useMemo(
    () => initialContent(templateJson, legacyHtml),
    // Only the first content matters; later saves must not remount.
    // eslint-disable-next-line react-hooks/exhaustive-deps
    []
  )
  const initialTheme = React.useRef(resolvedTheme)

  React.useEffect(() => {
    const container = containerRef.current
    if (!container) return
    let cancelled = false
    let instance: TemplaticalEditor | null = null

    ;(async () => {
      const ed = await init({
        container,
        content: initial,
        branding: false,
        // We render our own shadcn Alert below 768px instead.
        smallScreenNotice: false,
        uiTheme: initialTheme.current === "dark" ? "dark" : "light",
        changeDebounce: 1500,
        mergeTags: { syntax: MERGE_TAG_SYNTAX, tags: BUILTIN_MERGE_TAGS },
        render: {
          // MJML → HTML on the server (mrml); no mjml-browser in the bundle.
          compileMjml: async (mjml) => (await sdk().CompileMjml({ mjml })).compileMjml,
        },
        testEmail: {
          defaultRecipient: latest.current.testEmail?.defaultRecipient,
          send: async ({ recipient }) => {
            const t = latest.current.testEmail
            const editor = editorRef.current
            if (!editor) return
            const html = await editor.toHtml()
            await sdk().SendTestEmail({
              input: {
                brandId: latest.current.brandId,
                recipients: [recipient],
                subject: t?.subject || "Test email",
                html,
                plainText: htmlToPlainText(html),
                campaignId: t?.campaignId,
                aresEmailId: t?.aresEmailId,
                fromName: t?.fromName ?? undefined,
                fromEmail: t?.fromEmail ?? undefined,
                listId: listId ?? undefined,
              },
            })
          },
        },
        media: {
          maxFileSize: 5 * 1024 * 1024,
          list: async (params) => {
            const res = await sdk().BrandMedia({
              brandId: latest.current.brandId,
              first: 40,
              after: params?.cursor,
              search: params?.search,
            })
            const page = res.brand?.media
            return {
              items: (page?.nodes ?? []).map((a) => ({
                id: a.id,
                url: a.url,
                thumbnailUrl: a.thumbnailUrl ?? undefined,
                filename: a.filename,
                mimeType: a.mimeType ?? undefined,
                size: a.size ?? undefined,
                width: a.width ?? undefined,
                height: a.height ?? undefined,
                alt: a.alt ?? undefined,
              })),
              nextCursor: page?.pageInfo.hasNextPage ? (page.pageInfo.endCursor ?? undefined) : undefined,
            }
          },
          create: async ({ file, alt }) => {
            const { uploadMediaAsset: a } = await sdk().UploadMediaAsset({
              brandId: latest.current.brandId,
              file,
              alt,
            })
            return {
              id: a.id,
              url: a.url,
              thumbnailUrl: a.thumbnailUrl ?? undefined,
              filename: a.filename,
              mimeType: a.mimeType ?? undefined,
              size: a.size ?? undefined,
              width: a.width ?? undefined,
              height: a.height ?? undefined,
              alt: a.alt ?? undefined,
            }
          },
          update: false,
          delete: async (ids) => {
            await sdk().DeleteMediaAssets({ ids })
          },
          folders: false,
          replace: false,
          importFromUrl: false,
          checkUsage: false,
          frequentlyUsed: false,
          storage: false,
        },
        onChange: async () => {
          const editor = editorRef.current
          if (!editor || !latest.current.onSave) return
          try {
            await latest.current.onSave(await compile(editor))
          } catch (error) {
            latest.current.onError?.(error as Error)
          }
        },
        onDirtyChange: (dirty) => latest.current.onDirtyChange?.(dirty),
        onError: (error) => latest.current.onError?.(error),
      })
      if (cancelled) {
        ed.unmount()
        return
      }
      instance = ed
      editorRef.current = ed
      if (mergeTagsRef.current) ed.setMergeTags(mergeTagsRef.current)
    })()

    return () => {
      cancelled = true
      instance?.unmount()
      editorRef.current = null
    }
  }, [initial, compile, listId])

  // Keep the editor chrome in sync with next-themes.
  React.useEffect(() => {
    editorRef.current?.setTheme(resolvedTheme === "dark" ? "dark" : "light")
  }, [resolvedTheme])

  // List-specific merge tags (custom fields) once a list is known.
  React.useEffect(() => {
    if (!listId) return
    let cancelled = false
    sdk()
      .ListMergeTags({ id: listId })
      .then((res) => {
        if (cancelled || !res.list) return
        const tags: MergeTag[] = res.list.mergeTags.map((t) => ({
          label: t.label,
          value: t.value,
          group: t.group,
          description: t.description ?? undefined,
          sample: t.sample ?? undefined,
        }))
        mergeTagsRef.current = tags.length ? tags : BUILTIN_MERGE_TAGS
        editorRef.current?.setMergeTags(mergeTagsRef.current)
      })
      .catch(() => undefined)
    return () => {
      cancelled = true
    }
  }, [listId])

  return <div ref={containerRef} className={cn("email-editor isolate h-full min-h-0 w-full", className)} />
})
