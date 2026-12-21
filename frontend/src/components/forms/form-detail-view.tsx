"use client"

import * as React from "react"
import { usePathname, useRouter, useSearchParams } from "next/navigation"
import { DownloadIcon, FileInputIcon } from "lucide-react"

import { PageBody, PageHeader } from "@/components/page-header"
import { SetBreadcrumbs } from "@/components/shell/breadcrumbs"
import { useAccess } from "@/components/shell/me-context"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle } from "@/components/ui/empty"
import { Skeleton } from "@/components/ui/skeleton"
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs"
import { files } from "@/lib/files"
import { formatCount } from "@/lib/format"
import { useSdkQuery } from "@/lib/graphql/hooks"
import { brandHref } from "@/lib/routes"
import { FormApiTab } from "./form-api-tab"
import { FormSettingsTab } from "./form-settings-tab"
import { FormSubmissionsTab } from "./form-submissions-tab"
import { MODE_LABEL } from "./form-utils"

const TABS = [
  { value: "submissions", label: "Submissions" },
  { value: "settings", label: "Settings" },
  { value: "api", label: "API" },
] as const

type TabValue = (typeof TABS)[number]["value"]

export function FormDetailView({ brandId, formId }: { brandId: string; formId: string }) {
  const access = useAccess()
  const router = useRouter()
  const pathname = usePathname()
  const searchParams = useSearchParams()
  const tabs = TABS.filter((t) => t.value !== "settings" || access.writeForms)
  const raw = searchParams.get("tab")
  const tab: TabValue = tabs.some((t) => t.value === raw) ? (raw as TabValue) : "submissions"

  const setTab = (value: string) => {
    const params = new URLSearchParams(searchParams.toString())
    params.set("tab", value)
    router.replace(`${pathname}?${params.toString()}`, { scroll: false })
  }

  const { data, isPending } = useSdkQuery("FormDetail", { id: formId })
  const form = data?.form

  return (
    <PageBody>
      <SetBreadcrumbs
        brandId={brandId}
        items={[{ label: "Forms", href: brandHref(brandId, "forms") }, { label: isPending ? null : (form?.name ?? "Form") }]}
      />
      <PageHeader
        title={isPending ? <Skeleton className="h-8 w-56" /> : (form?.name ?? "Form")}
        description={
          form && (
            <span className="flex flex-wrap items-center gap-1.5">
              <Badge variant="outline">Subscribes: {MODE_LABEL[form.subscribeMode]}</Badge>
              {form.list && <Badge variant="secondary">{form.list.name}</Badge>}
              <span>{formatCount(form.submissionCount, "submission", "submissions")}</span>
            </span>
          )
        }
        actions={
          form && (
            <Button variant="outline" render={<a href={files.formSubmissionsCsv(formId)} download />} nativeButton={false}>
              <DownloadIcon data-icon="inline-start" />
              Export CSV
            </Button>
          )
        }
      />
      {!isPending && !form ? (
        <Empty className="border">
          <EmptyHeader>
            <EmptyMedia variant="icon">
              <FileInputIcon />
            </EmptyMedia>
            <EmptyTitle>Form not found</EmptyTitle>
            <EmptyDescription>It may have been deleted, or you don&apos;t have access to it.</EmptyDescription>
          </EmptyHeader>
        </Empty>
      ) : (
        <Tabs value={tab} onValueChange={(v) => setTab(String(v))} className="gap-4">
          <TabsList>
            {tabs.map((t) => (
              <TabsTrigger key={t.value} value={t.value}>
                {t.label}
              </TabsTrigger>
            ))}
          </TabsList>
          <TabsContent value="submissions">
            <FormSubmissionsTab brandId={brandId} formId={formId} fields={form?.fields ?? []} />
          </TabsContent>
          {access.writeForms && (
            <TabsContent value="settings">
              {form ? <FormSettingsTab brandId={brandId} form={form} /> : <Skeleton className="h-96 rounded-xl" />}
            </TabsContent>
          )}
          <TabsContent value="api">
            {form ? <FormApiTab form={form} /> : <Skeleton className="h-96 rounded-xl" />}
          </TabsContent>
        </Tabs>
      )}
    </PageBody>
  )
}
