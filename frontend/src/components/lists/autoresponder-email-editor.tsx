"use client"

import * as React from "react"
import Link from "next/link"
import { ArrowLeftIcon, CircleAlertIcon, CircleCheckIcon, ClockIcon, EyeIcon, Settings2Icon } from "lucide-react"

import { EmailEditorLazy, type EmailEditorHandle } from "@/components/email-editor/email-editor-lazy"
import { MergeTagInput, useMergeTagOptions } from "@/components/email-editor/merge-tag-picker"
import {
  PlainTextPanel,
  usePlainTextContent,
  type ContentSaveInput,
} from "@/components/email-editor/plain-text-panel"
import { EmailFormatToggle, type EmailFormat } from "@/components/email-editor/email-format"
import { TestSendDialog } from "@/components/email-editor/test-send-dialog"
import { UnsavedChangesGuard } from "@/components/email-editor/unsaved-changes-guard"
import { SetBreadcrumbs } from "@/components/shell/breadcrumbs"
import { useMe } from "@/components/shell/me-context"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Empty, EmptyDescription, EmptyHeader, EmptyTitle } from "@/components/ui/empty"
import { Separator } from "@/components/ui/separator"
import { Skeleton } from "@/components/ui/skeleton"
import { Spinner } from "@/components/ui/spinner"
import { Switch } from "@/components/ui/switch"
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs"
import { toast } from "@/components/ui/toast"
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip"
import { errorMessage } from "@/lib/graphql/errors"
import { useSdkMutation, useSdkQuery } from "@/lib/graphql/hooks"
import { brandHref } from "@/lib/routes"
import { delayLabel } from "./autoresponder-utils"
import { AutoresponderEmailSettingsSheet, type AresEmail } from "./autoresponder-email-settings-sheet"

type SaveState = "saved" | "dirty" | "saving" | "error"

function SaveStatus({ state }: { state: SaveState }) {
  switch (state) {
    case "saving":
      return (
        <Badge variant="outline">
          <Spinner />
          Saving
        </Badge>
      )
    case "dirty":
      return (
        <Badge variant="outline">
          <ClockIcon />
          Unsaved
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
      return (
        <Badge variant="secondary">
          <CircleCheckIcon />
          Saved
        </Badge>
      )
  }
}

function EditorScreen({ brandId, listId, email }: { brandId: string; listId: string; email: AresEmail }) {
  const me = useMe()
  const [subject, setSubject] = React.useState(email.subject)
  const [saveState, setSaveState] = React.useState<SaveState>("saved")
  const [dirty, setDirty] = React.useState(false)
  const [settingsOpen, setSettingsOpen] = React.useState(false)
  const backHref = brandHref(brandId, `lists/${encodeURIComponent(listId)}?tab=autoresponders`)

  const updateMeta = useSdkMutation("AutorespondersUpdateEmail", {
    invalidate: ["AutorespondersEmail", "AutorespondersForList"],
    successMessage: "Subject saved",
  })
  const toggle = useSdkMutation("AutorespondersSetEmailEnabled", {
    invalidate: ["AutorespondersEmail", "AutorespondersForList"],
    successMessage: (d) => (d.setAutoresponderEmailEnabled.enabled ? "Email enabled" : "Email paused"),
  })

  function saveSubject() {
    const next = subject.trim()
    if (!next || next === email.subject) {
      setSubject(email.subject)
      return
    }
    updateMeta.mutate({
      id: email.id,
      input: {
        subject: next,
        fromName: email.fromName,
        fromEmail: email.fromEmail,
        replyTo: email.replyTo,
        delayAmount: email.delayAmount,
        delayUnit: email.delayUnit,
        timezone: email.timezone,
        trackOpens: email.trackOpens,
        trackClicks: email.trackClicks,
        segmentIds: email.segments.nodes.map((s) => s.id),
        excludedSegmentIds: email.excludedSegments.nodes.map((s) => s.id),
      },
    })
  }

  const saveContent = useSdkMutation("AutorespondersUpdateEmailContent", {
    toastOnError: false,
    invalidate: ["AutorespondersEmail", "AutorespondersForList"],
  })
  const save = React.useCallback(
    async (content: ContentSaveInput) => {
      setSaveState("saving")
      try {
        await saveContent.mutateAsync({ id: email.id, content })
        setSaveState("saved")
      } catch (error) {
        setSaveState("error")
        toast.add({ title: "Couldn't save the email", description: errorMessage(error), type: "error" })
        // Rethrow so the editor keeps the edits dirty and can retry.
        throw error
      }
    },
    [email.id, saveContent]
  )

  const plain = usePlainTextContent({
    templateJson: email.templateJson,
    html: email.html,
    plainText: email.plainText,
    format: email.format,
    save,
  })
  const format = plain.format
  const [tab, setTab] = React.useState(format === "PLAIN" ? "plain" : "design")
  const tags = useMergeTagOptions(brandId, listId)
  const editorRef = React.useRef<EmailEditorHandle>(null)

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
  const sender = {
    fromName: email.fromName ?? email.autoresponder.list.brand.fromName,
    fromEmail: email.fromEmail ?? email.autoresponder.list.brand.fromEmail,
  }
  const plainFlush = plain.flush
  const flush = React.useCallback(async () => {
    await editorRef.current?.save()
    await plainFlush()
  }, [plainFlush])

  const onDirtyChange = React.useCallback((isDirty: boolean) => {
    setDirty(isDirty)
    if (isDirty) setSaveState((s) => (s === "saving" ? s : "dirty"))
  }, [])

  return (
    <Tabs value={tab} onValueChange={(v) => setTab(String(v))} className="flex flex-col gap-0">
      <SetBreadcrumbs brandId={brandId}
        items={[
          { label: "Lists", href: brandHref(brandId, "lists") },
          { label: email.autoresponder.list.name, href: backHref },
          { label: email.autoresponder.name, href: backHref },
          { label: email.subject || "Email" },
        ]}
      />
      <div className="flex h-14 shrink-0 items-center gap-2 border-b px-4">
        <Button variant="ghost" size="icon-sm" render={<Link href={backHref} />} nativeButton={false} aria-label="Back to autoresponders">
          <ArrowLeftIcon />
        </Button>
        <Separator orientation="vertical" className="data-vertical:h-4 data-vertical:self-auto" />
        <div className="max-w-md min-w-0 flex-1">
          <MergeTagInput
            aria-label="Subject"
            title="Subject — insert personalization tags with Personalize"
            placeholder="Subject"
            value={subject}
            onValueChange={setSubject}
            tags={tags}
            onBlur={(e) => {
              // Picking a tag focuses the popover; save once focus leaves the group.
              if (!e.currentTarget.closest("[data-slot=input-group]")?.contains(e.relatedTarget as Node)) saveSubject()
            }}
            onKeyDown={(e) => {
              if (e.key === "Enter") e.currentTarget.blur()
            }}
          />
        </div>
        <div className="hidden md:flex">
          <EmailFormatToggle value={format} disabled={plain.switching} onChange={(f) => void changeFormat(f)} />
        </div>
        {format === "BOTH" && (
          <TabsList className="hidden md:inline-flex">
            <TabsTrigger value="design">Design</TabsTrigger>
            <TabsTrigger value="plain">Plain text</TabsTrigger>
          </TabsList>
        )}
        <Badge variant="outline" className="hidden lg:inline-flex">
          <ClockIcon />
          {delayLabel(email.delayAmount, email.delayUnit, email.autoresponder.type)}
        </Badge>
        <div className="ml-auto flex items-center gap-2">
          <SaveStatus state={saveState} />
          {format === "PLAIN" && (
            <TestSendDialog
              size="sm"
              disabled={!plain.text.trim()}
              input={() => ({
                brandId,
                subject: email.subject,
                plainText: plain.text,
                format: "PLAIN",
                aresEmailId: email.id,
                fromName: sender.fromName,
                fromEmail: sender.fromEmail,
                listId,
              })}
            />
          )}
          <Tooltip>
            <TooltipTrigger
              render={
                <Switch
                  checked={email.enabled}
                  disabled={toggle.isPending}
                  onCheckedChange={(enabled) => toggle.mutate({ id: email.id, enabled })}
                  aria-label={email.enabled ? "Pause email" : "Enable email"}
                />
              }
            />
            <TooltipContent>{email.enabled ? "Sending is on" : "Paused"}</TooltipContent>
          </Tooltip>
          <Button
            variant="outline"
            size="sm"
            render={<a href={email.previewUrl} target="_blank" rel="noreferrer" />}
            nativeButton={false}
          >
            <EyeIcon data-icon="inline-start" />
            <span className="hidden sm:inline">Preview</span>
          </Button>
          <Button variant="outline" size="sm" onClick={() => setSettingsOpen(true)}>
            <Settings2Icon data-icon="inline-start" />
            <span className="hidden sm:inline">Settings</span>
          </Button>
        </div>
      </div>
      {/* 3.5rem app header + 3.5rem editor bar. No overflow-hidden/transform ancestors here. */}
      <TabsContent value="design" keepMounted className="h-[calc(100svh-7rem)] min-h-[32rem]">
        <EmailEditorLazy
          ref={editorRef}
          editorDocument={{ kind: "aresEmail", id: email.id }}
          brandId={brandId}
          listId={listId}
          templateJson={email.templateJson}
          legacyHtml={email.html}
          onSave={plain.onDesignSave}
          onRestored={(v) => {
            plain.adoptRestored(v)
            setTab(v.format === "PLAIN" ? "plain" : "design")
          }}
          onDirtyChange={onDirtyChange}
          onError={(error) => toast.add({ title: "Editor error", description: error.message, type: "error" })}
          testEmail={{
            subject: email.subject,
            defaultRecipient: me.email,
            aresEmailId: email.id,
            ...sender,
            format: format === "HTML" ? "HTML" : "BOTH",
          }}
        />
      </TabsContent>
      <TabsContent value="plain" className="h-[calc(100svh-7rem)] min-h-[32rem] overflow-y-auto">
        <PlainTextPanel state={plain} brandId={brandId} listId={listId} />
      </TabsContent>
      <UnsavedChangesGuard dirty={dirty || plain.dirty || saveState === "saving"} flush={flush} />
      <AutoresponderEmailSettingsSheet email={email} open={settingsOpen} onOpenChange={setSettingsOpen} />
    </Tabs>
  )
}

export function AutoresponderEmailEditor({
  brandId,
  listId,
  emailId,
}: {
  brandId: string
  listId: string
  emailId: string
}) {
  const { data, isPending, isError } = useSdkQuery("AutorespondersEmail", { id: emailId }, { refetchOnMount: "always" })
  if (isPending) {
    return (
      <div className="flex flex-col">
        <div className="flex h-14 items-center gap-2 border-b px-4">
          <Skeleton className="h-8 w-64" />
        </div>
        <Skeleton className="h-[calc(100svh-7rem)] rounded-none" />
      </div>
    )
  }
  const email = data?.autoresponderEmail
  if (isError || !email) {
    return (
      <Empty className="m-6 border">
        <EmptyHeader>
          <EmptyTitle>Email not found</EmptyTitle>
          <EmptyDescription>It may have been deleted, or you don&apos;t have access.</EmptyDescription>
        </EmptyHeader>
      </Empty>
    )
  }
  // Mount the editor once per email; refetches update the bar but never remount the canvas.
  return <EditorScreen key={email.id} brandId={brandId} listId={listId} email={email} />
}
