"use client"

import * as React from "react"
import { createPortal } from "react-dom"
import { useQueryClient } from "@tanstack/react-query"
import Link from "next/link"
import { ArrowLeftIcon, CheckIcon, CircleAlertIcon, ExternalLinkIcon, SendIcon } from "lucide-react"

import { EmailEditorLazy } from "@/components/email-editor/email-editor-lazy"
import {
  PlainTextPanel,
  usePlainTextContent,
  type ContentSaveInput,
  type PlainTextState,
} from "@/components/email-editor/plain-text-panel"
import { EmailFormatToggle, type EmailFormat } from "@/components/email-editor/email-format"
import { TestSendDialog } from "@/components/email-editor/test-send-dialog"
import { UnsavedChangesGuard } from "@/components/email-editor/unsaved-changes-guard"
import type { EmailEditorHandle } from "@/components/email-editor/email-editor-lazy"
import { useGuardedRouter } from "@/components/shell/navigation-guard"
import { SetBreadcrumbs } from "@/components/shell/breadcrumbs"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import { Separator } from "@/components/ui/separator"
import { Skeleton } from "@/components/ui/skeleton"
import { Spinner } from "@/components/ui/spinner"
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs"
import { toast } from "@/components/ui/toast"
import type { TemplatesEditorQuery } from "@/gql/sdk"
import { files } from "@/lib/files"
import { errorMessage } from "@/lib/graphql/errors"
import { useSdkMutation, useSdkQuery } from "@/lib/graphql/hooks"
import { brandHref } from "@/lib/routes"

type SaveState = "idle" | "saving" | "saved" | "error"

function SaveBadge({ state }: { state: SaveState }) {
  switch (state) {
    case "saving":
      return (
        <Badge variant="outline">
          <Spinner />
          Saving…
        </Badge>
      )
    case "saved":
      return (
        <Badge variant="secondary">
          <CheckIcon />
          Saved
        </Badge>
      )
    case "error":
      return (
        <Badge variant="destructive">
          <CircleAlertIcon />
          Not saved
        </Badge>
      )
    default:
      return <Badge variant="outline">Autosave on</Badge>
  }
}

export function TemplateEditor({ brandId, templateId }: { brandId: string; templateId: string }) {
  const router = useGuardedRouter()
  const { data, isPending } = useSdkQuery("TemplatesEditor", { id: templateId }, { staleTime: Infinity })
  const template = data?.template
  const [name, setName] = React.useState<string | null>(null)
  const [saveState, setSaveState] = React.useState<SaveState>("idle")
  const [tab, setTab] = React.useState("design")
  // Format switch + tabs, rendered by the loaded content into the toolbar.
  const [formatSlot, setFormatSlot] = React.useState<HTMLDivElement | null>(null)

  const saveContent = useSdkMutation("TemplatesUpdateContent", {
    toastOnError: false,
    invalidate: ["TemplatesGallery"],
  })
  const queryClient = useQueryClient()
  const rename = useSdkMutation("TemplatesRename", {
    invalidate: ["TemplatesGallery"],
    // Patch the name in place: refetching TemplatesEditor would reload content mid-edit.
    onSuccess: (res) =>
      queryClient.setQueryData<TemplatesEditorQuery>(["TemplatesEditor", { id: templateId }], (old) =>
        old?.template ? { ...old, template: { ...old.template, name: res.updateTemplate.name } } : old
      ),
  })
  const useInCampaign = useSdkMutation("TemplatesUseInCampaign", {
    invalidate: ["CampaignList", "DashboardOverview"],
    onSuccess: (res) =>
      router.push(brandHref(brandId, `campaigns/${encodeURIComponent(res.createCampaign.id)}/edit?step=details`)),
  })

  const save = React.useCallback(
    async (content: ContentSaveInput) => {
      setSaveState("saving")
      try {
        await saveContent.mutateAsync({ id: templateId, content })
        setSaveState("saved")
      } catch (error) {
        setSaveState("error")
        toast.add({ title: "Couldn't save the template", description: errorMessage(error), type: "error" })
        // Rethrow so the editor keeps the edits dirty and can retry.
        throw error
      }
    },
    [saveContent, templateId]
  )

  function commitName() {
    if (!template || name === null) return
    const next = name.trim()
    if (!next || next === template.name) {
      setName(null)
      return
    }
    rename.mutate(
      {
        id: template.id,
        input: {
          name: next,
          fromName: template.fromName,
          fromEmail: template.fromEmail,
          replyTo: template.replyTo,
        },
      },
      { onSettled: () => setName(null) }
    )
  }

  const galleryHref = brandHref(brandId, "templates")
  const brand = template?.brand

  return (
    <Tabs value={tab} onValueChange={(v) => setTab(String(v))} className="flex flex-col gap-0">
      <SetBreadcrumbs brandId={brandId}
        items={[
          { label: "Templates", href: galleryHref },
          { label: template?.name ?? null },
        ]}
      />
      <div className="flex h-12 shrink-0 items-center gap-2 border-b px-4">
        <Button variant="ghost" size="icon-sm" render={<Link href={galleryHref} />} nativeButton={false} aria-label="Back to templates">
          <ArrowLeftIcon />
        </Button>
        <Separator orientation="vertical" className="data-vertical:h-4 data-vertical:self-auto" />
        {isPending ? (
          <Skeleton className="h-7 w-48" />
        ) : (
          <Input
            value={name ?? template?.name ?? ""}
            onChange={(event) => setName(event.target.value)}
            onBlur={commitName}
            onKeyDown={(event) => {
              if (event.key === "Enter") event.currentTarget.blur()
            }}
            aria-label="Template name"
            className="h-8 max-w-64"
          />
        )}
        <div ref={setFormatSlot} className="flex items-center gap-2" />
        <SaveBadge state={saveState} />
        <div className="ml-auto flex items-center gap-2">
          {template && (
            <Button
              variant="outline"
              size="sm"
              render={<a href={files.templatePreview(template.id)} target="_blank" rel="noreferrer" />}
              nativeButton={false}
            >
              <ExternalLinkIcon data-icon="inline-start" />
              Preview
            </Button>
          )}
          <Button
            size="sm"
            disabled={!template || useInCampaign.isPending}
            onClick={() =>
              template &&
              useInCampaign.mutate({
                brandId,
                input: {
                  title: template.name,
                  subject: template.name,
                  fromName: template.fromName ?? brand?.fromName ?? "",
                  fromEmail: template.fromEmail ?? brand?.fromEmail ?? "",
                  replyTo: template.replyTo ?? template.fromEmail ?? brand?.fromEmail ?? "",
                  templateId: template.id,
                },
              })
            }
          >
            {useInCampaign.isPending ? <Spinner data-icon="inline-start" /> : <SendIcon data-icon="inline-start" />}
            Use in campaign
          </Button>
        </div>
      </div>
      {/* Definite height: viewport − site header (56px) − toolbar (49px). */}
      {template ? (
        <TemplateContentTabs
          template={template}
          brandId={brandId}
          save={save}
          onDirty={(d) => {
            if (d) setSaveState((s) => (s === "saving" ? s : "idle"))
          }}
          setTab={setTab}
          toolbarSlot={formatSlot}
        />
      ) : (
        <div className="h-[calc(100svh-105px)] min-h-[480px]">
          <Skeleton className="size-full rounded-none" />
        </div>
      )}
    </Tabs>
  )
}

type LoadedTemplate = NonNullable<TemplatesEditorQuery["template"]>

/** Design + plain-text panels; mounted once the template has loaded so the plain-text state seeds correctly. */
function TemplateContentTabs({
  template,
  brandId,
  save,
  onDirty,
  setTab,
  toolbarSlot,
}: {
  template: LoadedTemplate
  brandId: string
  save: (content: ContentSaveInput) => Promise<void>
  onDirty: (dirty: boolean) => void
  setTab: (tab: string) => void
  toolbarSlot: HTMLElement | null
}) {
  const plain: PlainTextState = usePlainTextContent({
    templateJson: template.templateJson,
    html: template.html,
    plainText: template.plainText,
    format: template.format,
    save,
  })
  const format = plain.format
  React.useEffect(() => {
    if (template.format === "PLAIN") setTab("plain")
  }, [template.format, setTab])

  async function changeFormat(next: EmailFormat) {
    try {
      await editorRef.current?.save()
      const { fromDesign } = await plain.setFormat(next)
      setTab(next === "PLAIN" ? "plain" : "design")
      if (fromDesign)
        toast.add({
          title: "Started from your design",
          description: "The design is kept; switch back to HTML any time.",
          type: "success",
        })
    } catch {
      // The save handler already reported it.
    }
  }
  const editorRef = React.useRef<EmailEditorHandle>(null)
  const [editorDirty, setEditorDirty] = React.useState(false)
  const plainFlush = plain.flush
  const flush = React.useCallback(async () => {
    await editorRef.current?.save()
    await plainFlush()
  }, [plainFlush])
  return (
    <>
      {toolbarSlot &&
        createPortal(
          <>
            <div className="hidden items-center gap-2 md:flex">
              <EmailFormatToggle value={format} disabled={plain.switching} onChange={(f) => void changeFormat(f)} />
              {format === "BOTH" && (
                <TabsList>
                  <TabsTrigger value="design">Design</TabsTrigger>
                  <TabsTrigger value="plain">Plain text</TabsTrigger>
                </TabsList>
              )}
            </div>
            {format === "PLAIN" && (
              <TestSendDialog
                size="sm"
                disabled={!plain.text.trim()}
                input={() => ({
                  brandId,
                  subject: template.name,
                  plainText: plain.text,
                  format: "PLAIN",
                  fromName: template.fromName,
                  fromEmail: template.fromEmail,
                  replyTo: template.replyTo,
                })}
              />
            )}
          </>,
          toolbarSlot
        )}
      <UnsavedChangesGuard dirty={editorDirty || plain.dirty} flush={flush} />
      <TabsContent value="design" keepMounted className="h-[calc(100svh-105px)] min-h-[480px]">
          <EmailEditorLazy
            ref={editorRef}
            editorDocument={{ kind: "template", id: template.id }}
            brandId={brandId}
            templateJson={template.templateJson}
            legacyHtml={template.html}
            onSave={plain.onDesignSave}
            onRestored={(v) => {
              plain.adoptRestored(v)
              setTab(v.format === "PLAIN" ? "plain" : "design")
            }}
            onDirtyChange={(d) => {
              setEditorDirty(d)
              onDirty(d)
            }}
            onError={(error) => toast.add({ title: "Editor error", description: error.message, type: "error" })}
            testEmail={{
              subject: template.name,
              fromName: template.fromName,
              fromEmail: template.fromEmail,
              format: format === "HTML" ? "HTML" : "BOTH",
            }}
          />
      </TabsContent>
      <TabsContent value="plain" className="h-[calc(100svh-105px)] min-h-[480px] overflow-y-auto">
        <PlainTextPanel state={plain} brandId={brandId} />
      </TabsContent>
    </>
  )
}
