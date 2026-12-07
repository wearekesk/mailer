"use client"

import * as React from "react"
import { convertHtmlTemplate } from "@templatical/import-html"
import { CheckIcon, CircleAlertIcon, FileCodeIcon, LinkIcon, UploadIcon } from "lucide-react"

import { EmailEditorLazy, type EmailEditorHandle } from "@/components/email-editor/email-editor-lazy"
import {
  PlainTextPanel,
  usePlainTextContent,
  type ContentSaveInput,
} from "@/components/email-editor/plain-text-panel"
import { EmailFormatToggle, type EmailFormat } from "@/components/email-editor/email-format"
import { UnsavedChangesGuard } from "@/components/email-editor/unsaved-changes-guard"
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog"
import { Field, FieldDescription, FieldGroup, FieldLabel } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Spinner } from "@/components/ui/spinner"
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs"
import { toast } from "@/components/ui/toast"
import { errorMessage } from "@/lib/graphql/errors"
import { useSdkMutation } from "@/lib/graphql/hooks"
import { sdk } from "@/lib/graphql/sdk"
import type { EditableCampaign } from "./types"

type SaveState = "idle" | "saving" | "saved" | "error"

function ImportHtmlDialog({
  brandId,
  onImported,
}: {
  brandId: string
  onImported: (html: string) => Promise<void>
}) {
  const [open, setOpen] = React.useState(false)
  const [mode, setMode] = React.useState("url")
  const [url, setUrl] = React.useState("")
  const [file, setFile] = React.useState<File | null>(null)
  const [pending, setPending] = React.useState(false)

  async function run() {
    setPending(true)
    try {
      const html =
        mode === "url"
          ? (await sdk().CampaignFetchHtml({ brandId, url: url.trim() })).fetchHtmlFromUrl
          : file
            ? (await sdk().CampaignReadHtmlUpload({ file })).readHtmlUpload
            : ""
      if (!html.trim()) throw new Error("The document is empty.")
      await onImported(html)
      setOpen(false)
      setUrl("")
      setFile(null)
    } catch (error) {
      toast.add({ title: "Import failed", description: errorMessage(error), type: "error" })
    } finally {
      setPending(false)
    }
  }

  const ready = mode === "url" ? /^https?:\/\//i.test(url.trim()) : file !== null

  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger render={<Button variant="outline" size="sm" />}>
        <FileCodeIcon data-icon="inline-start" />
        Import HTML
      </DialogTrigger>
      <DialogContent className="sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>Import HTML</DialogTitle>
          <DialogDescription>
            Bring in an existing email. It is converted into editable blocks; anything that can&apos;t be
            mapped is kept as an HTML block.
          </DialogDescription>
        </DialogHeader>
        <Tabs value={mode} onValueChange={(v) => setMode(String(v))}>
          <TabsList className="w-full">
            <TabsTrigger value="url">
              <LinkIcon />
              From URL
            </TabsTrigger>
            <TabsTrigger value="file">
              <UploadIcon />
              Upload file
            </TabsTrigger>
          </TabsList>
          <TabsContent value="url" className="pt-2">
            <FieldGroup>
              <Field>
                <FieldLabel htmlFor="import-url">Page URL</FieldLabel>
                <Input
                  id="import-url"
                  type="url"
                  placeholder="https://example.com/email.html"
                  value={url}
                  onChange={(e) => setUrl(e.target.value)}
                />
                <FieldDescription>Fetched by the server.</FieldDescription>
              </Field>
            </FieldGroup>
          </TabsContent>
          <TabsContent value="file" className="pt-2">
            <FieldGroup>
              <Field>
                <FieldLabel htmlFor="import-file">HTML file</FieldLabel>
                <Input
                  id="import-file"
                  type="file"
                  accept=".html,.htm,text/html"
                  onChange={(e) => setFile(e.target.files?.[0] ?? null)}
                />
              </Field>
            </FieldGroup>
          </TabsContent>
        </Tabs>
        <Alert>
          <CircleAlertIcon />
          <AlertTitle>This replaces the current design</AlertTitle>
          <AlertDescription>Everything in the editor now will be overwritten.</AlertDescription>
        </Alert>
        <DialogFooter>
          <Button variant="outline" onClick={() => setOpen(false)} disabled={pending}>
            Cancel
          </Button>
          <Button variant="destructive" onClick={run} disabled={!ready || pending}>
            {pending && <Spinner data-icon="inline-start" />}
            Replace content
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}

function SaveBadge({ state }: { state: SaveState }) {
  if (state === "saving")
    return (
      <Badge variant="outline">
        <Spinner />
        Saving…
      </Badge>
    )
  if (state === "saved")
    return (
      <Badge variant="secondary">
        <CheckIcon />
        Saved
      </Badge>
    )
  if (state === "error")
    return (
      <Badge variant="destructive">
        <CircleAlertIcon />
        Not saved
      </Badge>
    )
  return <Badge variant="outline">Autosave on</Badge>
}

export function ContentStep({
  campaign,
  brandId,
  toolbar,
}: {
  campaign: EditableCampaign
  brandId: string
  /** Extra controls rendered on the right of the toolbar (step navigation). */
  toolbar?: React.ReactNode
}) {
  const editorRef = React.useRef<EmailEditorHandle>(null)
  const [doc, setDoc] = React.useState(() => ({
    templateJson: campaign.templateJson,
    html: campaign.html,
    version: 0,
  }))
  const [saveState, setSaveState] = React.useState<SaveState>("idle")
  const [dirty, setDirty] = React.useState(false)
  const firstListId = campaign.audience.lists.nodes[0]?.id ?? null

  const saveContent = useSdkMutation("CampaignUpdateContent", {
    toastOnError: false,
    // Review & send reads html/templateJson from CampaignEdit (readiness, test send) and checks its links.
    invalidate: ["CampaignEdit", "CampaignLinkCheck", "CampaignList"],
  })

  const save = React.useCallback(
    async (content: ContentSaveInput) => {
      setSaveState("saving")
      try {
        await saveContent.mutateAsync({ id: campaign.id, content })
        setSaveState("saved")
      } catch (error) {
        setSaveState("error")
        toast.add({ title: "Couldn't save the email", description: errorMessage(error), type: "error" })
        // Rethrow so the editor keeps the edits dirty and can retry.
        throw error
      }
    },
    [campaign.id, saveContent]
  )

  const plain = usePlainTextContent({
    templateJson: campaign.templateJson,
    html: campaign.html,
    plainText: campaign.plainText,
    format: campaign.format,
    save,
  })
  const format = plain.format
  const [tab, setTab] = React.useState(format === "PLAIN" ? "plain" : "design")

  async function changeFormat(next: EmailFormat) {
    try {
      // Save pending design edits first so the switch works from the latest HTML.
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

  // Save editor edits and hand-written plain text before navigating away.
  const plainFlush = plain.flush
  const flush = React.useCallback(async () => {
    await editorRef.current?.save()
    await plainFlush()
  }, [plainFlush])


  async function importHtml(html: string) {
    const { content } = convertHtmlTemplate(html)
    await plain.replaceDesign({ templateJson: content, html })
    // Remount the editor on the converted document.
    setDoc((d) => ({ templateJson: content, html, version: d.version + 1 }))
    setSaveState("saved")
    toast.add({ title: "HTML imported", description: "Review blocks that fell back to HTML.", type: "success" })
  }

  return (
    <Tabs value={tab} onValueChange={(v) => setTab(String(v))} className="flex flex-col gap-0">
      <UnsavedChangesGuard dirty={dirty || plain.dirty} flush={flush} />
      <div className="flex h-12 shrink-0 items-center justify-between gap-2 overflow-x-auto border-b px-4">
        <div className="flex items-center gap-2">
          <EmailFormatToggle value={format} disabled={plain.switching} onChange={(f) => void changeFormat(f)} />
          {format === "BOTH" && (
            <TabsList>
              <TabsTrigger value="design">Design</TabsTrigger>
              <TabsTrigger value="plain">Plain text</TabsTrigger>
            </TabsList>
          )}
          <SaveBadge state={saveState} />
          {format !== "PLAIN" && <ImportHtmlDialog brandId={brandId} onImported={importHtml} />}
        </div>
        <div className="flex items-center gap-2">{toolbar}</div>
      </div>
      {/* Definite height: viewport − site header (56px) − stepper (57px) − toolbar (49px). */}
      <TabsContent value="design" keepMounted className="h-[calc(100svh-162px)] min-h-[480px]">
        <EmailEditorLazy
          editorDocument={{ kind: "campaign", id: campaign.id }}
          key={doc.version}
          ref={editorRef}
          brandId={brandId}
          templateJson={doc.templateJson}
          legacyHtml={doc.html}
          listId={firstListId}
          onSave={plain.onDesignSave}
          onRestored={(v) => {
            plain.adoptRestored(v)
            setTab(v.format === "PLAIN" ? "plain" : "design")
          }}
          onDirtyChange={(d) => {
            setDirty(d)
            if (d) setSaveState((s) => (s === "saving" ? s : "idle"))
          }}
          onError={(error) => toast.add({ title: "Editor error", description: error.message, type: "error" })}
          testEmail={{
            subject: campaign.subject,
            campaignId: campaign.id,
            fromName: campaign.fromName,
            fromEmail: campaign.fromEmail,
            format: format === "HTML" ? "HTML" : "BOTH",
          }}
        />
      </TabsContent>
      <TabsContent value="plain" className="h-[calc(100svh-162px)] min-h-[480px] overflow-y-auto">
        <PlainTextPanel state={plain} brandId={brandId} listId={firstListId} />
      </TabsContent>
    </Tabs>
  )
}
