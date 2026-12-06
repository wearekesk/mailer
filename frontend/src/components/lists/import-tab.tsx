"use client"

import { useAccess } from "@/components/shell/me-context"
import * as React from "react"
import { DownloadIcon, FileSpreadsheetIcon, SquareIcon, UploadIcon } from "lucide-react"

import { ImportStatusBadge } from "@/components/status-badge"
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert"
import { Button } from "@/components/ui/button"
import { Card, CardAction, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "@/components/ui/card"
import { Checkbox } from "@/components/ui/checkbox"
import {
  Field,
  FieldContent,
  FieldDescription,
  FieldGroup,
  FieldLabel,
  FieldLegend,
  FieldSet,
} from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Item, ItemContent, ItemDescription, ItemGroup, ItemTitle } from "@/components/ui/item"
import { Progress, ProgressLabel, ProgressValue } from "@/components/ui/progress"
import { RadioGroup, RadioGroupItem } from "@/components/ui/radio-group"
import { Spinner } from "@/components/ui/spinner"
import type { ImportJobFieldsFragment, SchemaImportMode } from "@/gql/sdk"
import { files } from "@/lib/files"
import { formatBytes, formatDateTime, formatNumber } from "@/lib/format"
import { useSdkMutation, useSdkQuery } from "@/lib/graphql/hooks"

const MODES: { value: SchemaImportMode; title: string; description: string }[] = [
  { value: "ADD", title: "Add new subscribers", description: "Insert rows that aren't on the list yet. Existing contacts are skipped." },
  { value: "UPDATE", title: "Update existing", description: "Update the name and custom fields of contacts already on the list." },
  { value: "UNSUBSCRIBE", title: "Unsubscribe", description: "Mark every matching email as unsubscribed." },
  { value: "DELETE", title: "Delete", description: "Permanently remove every matching email from the list." },
]

const ACTIVE = new Set(["QUEUED", "RUNNING"])

function JobCard({ job }: { job: ImportJobFieldsFragment }) {
  const access = useAccess()
  const cancel = useSdkMutation("ImportsCancel", { invalidate: ["ImportsJob", "ImportsLatest"], successMessage: "Import cancelled" })
  const running = ACTIVE.has(job.status)
  const percent = job.totalRows ? Math.min(100, Math.round((job.processedRows / job.totalRows) * 100)) : running ? null : 100
  const stats = [
    { label: "Processed", value: job.totalRows ? `${formatNumber(job.processedRows)} / ${formatNumber(job.totalRows)}` : formatNumber(job.processedRows) },
    { label: "Affected", value: formatNumber(job.affected) },
    { label: "Skipped", value: formatNumber(job.skipped) },
  ]
  return (
    <Card>
      <CardHeader>
        <CardTitle className="flex items-center gap-2">
          <FileSpreadsheetIcon />
          <span className="truncate">{job.filename ?? "CSV import"}</span>
        </CardTitle>
        <CardDescription>
          {MODES.find((m) => m.value === job.mode)?.title} · started {formatDateTime(job.startedAt)}
          {job.finishedAt && ` · finished ${formatDateTime(job.finishedAt)}`}
        </CardDescription>
        <CardAction>
          <ImportStatusBadge status={job.status} />
        </CardAction>
      </CardHeader>
      <CardContent className="flex flex-col gap-4">
        <Progress value={percent}>
          <ProgressLabel>{running ? "Importing…" : "Progress"}</ProgressLabel>
          <ProgressValue />
        </Progress>
        <ItemGroup className="grid gap-2 sm:grid-cols-3">
          {stats.map((s) => (
            <Item key={s.label} variant="muted" size="sm">
              <ItemContent>
                <ItemDescription>{s.label}</ItemDescription>
                <ItemTitle className="tabular-nums">{s.value}</ItemTitle>
              </ItemContent>
            </Item>
          ))}
        </ItemGroup>
        {job.error && (
          <Alert variant="destructive">
            <AlertTitle>Import failed</AlertTitle>
            <AlertDescription>{job.error}</AlertDescription>
          </Alert>
        )}
      </CardContent>
      {(running || job.skipped > 0) && (
        <CardFooter className="gap-2">
          {running && (
            <Button variant="outline" disabled={cancel.isPending || !access.writeSubscribers} onClick={() => cancel.mutate({ id: job.id })}>
              <SquareIcon data-icon="inline-start" />
              Stop import
            </Button>
          )}
          {job.skipped > 0 && (
            <Button
              variant="outline"
              render={<a href={job.skippedRowsUrl ?? files.importSkippedCsv(job.id)} download />}
              nativeButton={false}
            >
              <DownloadIcon data-icon="inline-start" />
              Skipped rows
            </Button>
          )}
        </CardFooter>
      )}
    </Card>
  )
}

export function ImportTab({ listId }: { listId: string }) {
  const fileRef = React.useRef<HTMLInputElement>(null)
  const [file, setFile] = React.useState<File | null>(null)
  const [mode, setMode] = React.useState<SchemaImportMode>("ADD")
  const [hasHeader, setHasHeader] = React.useState(true)
  const [jobId, setJobId] = React.useState<string | null>(null)

  const latest = useSdkQuery("ImportsLatest", { listId })
  const activeId = jobId ?? latest.data?.list?.latestImport?.id ?? null
  const job = useSdkQuery(
    "ImportsJob",
    { id: activeId ?? "" },
    {
      enabled: !!activeId,
      refetchInterval: (query) => {
        const status = query.state.data?.importJob?.status
        return !status || ACTIVE.has(status) ? 1500 : false
      },
    }
  )
  const current = job.data?.importJob ?? latest.data?.list?.latestImport ?? null

  const start = useSdkMutation("ImportsStart", {
    invalidate: ["ImportsLatest"],
    successMessage: "Import started",
    onSuccess: (d) => {
      setJobId(d.startSubscriberImport.id)
      setFile(null)
      if (fileRef.current) fileRef.current.value = ""
    },
  })

  // Refresh counts once a job finishes.
  const finishedRef = React.useRef<string | null>(null)
  const { refetch: refetchLatest } = latest
  React.useEffect(() => {
    if (current && !ACTIVE.has(current.status) && finishedRef.current !== current.id && jobId === current.id) {
      finishedRef.current = current.id
      void refetchLatest()
    }
  }, [current, jobId, refetchLatest])

  const busy = !!current && ACTIVE.has(current.status)

  return (
    <div className="grid gap-6 lg:grid-cols-[minmax(0,3fr)_minmax(0,2fr)]">
      <Card>
        <CardHeader>
          <CardTitle>Import from CSV</CardTitle>
          <CardDescription>
            Columns: <code>email</code>, then optionally <code>name</code> and your custom fields in order. Max 5 MB.
          </CardDescription>
          <CardAction>
            <Button variant="link" render={<a href={files.sampleImportCsv()} download />} nativeButton={false}>
              <DownloadIcon data-icon="inline-start" />
              Sample CSV
            </Button>
          </CardAction>
        </CardHeader>
        <CardContent>
          <form
            id="import-form"
            onSubmit={(e) => {
              e.preventDefault()
              if (file) start.mutate({ input: { listId, file, mode, hasHeader } })
            }}
          >
            <FieldGroup>
              <Field>
                <FieldLabel htmlFor="import-file">CSV file</FieldLabel>
                <Input
                  ref={fileRef}
                  id="import-file"
                  type="file"
                  accept=".csv,text/csv"
                  className="h-24 cursor-pointer border-dashed"
                  onChange={(e) => setFile(e.target.files?.[0] ?? null)}
                />
                <FieldDescription>
                  {file ? `${file.name} · ${formatBytes(file.size)}` : "Choose or drop a .csv file."}
                </FieldDescription>
              </Field>
              <FieldSet>
                <FieldLegend variant="label">What should each row do?</FieldLegend>
                <RadioGroup value={mode} onValueChange={(v) => setMode(v as SchemaImportMode)}>
                  {MODES.map((m) => (
                    <FieldLabel key={m.value} htmlFor={`import-mode-${m.value}`}>
                      <Field orientation="horizontal">
                        <FieldContent>
                          <div className="font-medium">{m.title}</div>
                          <FieldDescription>{m.description}</FieldDescription>
                        </FieldContent>
                        <RadioGroupItem value={m.value} id={`import-mode-${m.value}`} />
                      </Field>
                    </FieldLabel>
                  ))}
                </RadioGroup>
              </FieldSet>
              <Field orientation="horizontal">
                <Checkbox id="import-header" checked={hasHeader} onCheckedChange={(v) => setHasHeader(!!v)} />
                <FieldLabel htmlFor="import-header" className="font-normal">
                  First row is a header
                </FieldLabel>
              </Field>
            </FieldGroup>
          </form>
        </CardContent>
        <CardFooter>
          <Button type="submit" form="import-form" disabled={!file || start.isPending || busy}>
            {start.isPending ? <Spinner data-icon="inline-start" /> : <UploadIcon data-icon="inline-start" />}
            Start import
          </Button>
        </CardFooter>
      </Card>
      <div className="flex flex-col gap-4">
        {current ? (
          <JobCard job={current} />
        ) : (
          <Alert>
            <FileSpreadsheetIcon />
            <AlertTitle>No imports yet</AlertTitle>
            <AlertDescription>
              Progress appears here while a file is processed. You can leave the page; the import keeps running.
            </AlertDescription>
          </Alert>
        )}
      </div>
    </div>
  )
}
