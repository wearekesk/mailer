"use client"

import * as React from "react"
import Link from "next/link"
import { useRouter } from "next/navigation"
import { ArrowLeftIcon, CheckIcon, CircleAlertIcon, ExternalLinkIcon, SendIcon } from "lucide-react"

import {
  EmailEditorLazy,
  type EmailContent,
} from "@/components/email-editor/email-editor-lazy"
import { UnsavedChangesGuard } from "@/components/email-editor/unsaved-changes-guard"
import { SetBreadcrumbs } from "@/components/shell/breadcrumbs"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import { Separator } from "@/components/ui/separator"
import { Skeleton } from "@/components/ui/skeleton"
import { Spinner } from "@/components/ui/spinner"
import { toast } from "@/components/ui/toast"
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
  const router = useRouter()
  const { data, isPending } = useSdkQuery("TemplatesEditor", { id: templateId }, { staleTime: Infinity })
  const template = data?.template
  const [name, setName] = React.useState<string | null>(null)
  const [saveState, setSaveState] = React.useState<SaveState>("idle")
  const [dirty, setDirty] = React.useState(false)

  const saveContent = useSdkMutation("TemplatesUpdateContent", {
    toastOnError: false,
    invalidate: ["TemplatesGallery"],
  })
  const rename = useSdkMutation("TemplatesRename", { invalidate: ["TemplatesGallery"] })
  const useInCampaign = useSdkMutation("TemplatesUseInCampaign", {
    onSuccess: (res) =>
      router.push(brandHref(brandId, `campaigns/${encodeURIComponent(res.createCampaign.id)}/edit?step=details`)),
  })

  const onSave = React.useCallback(
    async (content: EmailContent) => {
      setSaveState("saving")
      try {
        await saveContent.mutateAsync({
          id: templateId,
          content: { templateJson: content.templateJson, html: content.html, plainText: content.plainText },
        })
        setSaveState("saved")
        setDirty(false)
      } catch (error) {
        setSaveState("error")
        toast.add({ title: "Couldn't save the template", description: errorMessage(error), type: "error" })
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
    <div className="flex flex-col">
      <SetBreadcrumbs
        items={[
          { label: brand?.name ?? "Brand", href: brandHref(brandId) },
          { label: "Templates", href: galleryHref },
          { label: template?.name ?? "Template" },
        ]}
      />
      <UnsavedChangesGuard dirty={dirty} />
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
      <div className="h-[calc(100svh-105px)] min-h-[480px]">
        {template ? (
          <EmailEditorLazy
            brandId={brandId}
            templateJson={template.templateJson}
            legacyHtml={template.html}
            onSave={onSave}
            onDirtyChange={(d) => {
              setDirty(d)
              if (d) setSaveState((s) => (s === "saving" ? s : "idle"))
            }}
            onError={(error) => toast.add({ title: "Editor error", description: error.message, type: "error" })}
            testEmail={{ subject: template.name, fromName: template.fromName, fromEmail: template.fromEmail }}
          />
        ) : (
          <Skeleton className="size-full rounded-none" />
        )}
      </div>
    </div>
  )
}
