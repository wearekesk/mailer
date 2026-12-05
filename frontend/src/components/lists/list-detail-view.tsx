"use client"

import * as React from "react"
import { usePathname, useRouter, useSearchParams } from "next/navigation"
import { DownloadIcon, UploadIcon } from "lucide-react"

import { KpiCard, KpiGrid } from "@/components/kpi-card"
import { PageBody, PageHeader } from "@/components/page-header"
import { SetBreadcrumbs } from "@/components/shell/breadcrumbs"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { ScrollArea, ScrollBar } from "@/components/ui/scroll-area"
import { Skeleton } from "@/components/ui/skeleton"
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs"
import { files } from "@/lib/files"
import { formatNumber, formatPercent, ratio } from "@/lib/format"
import { useSdkQuery } from "@/lib/graphql/hooks"
import { brandHref } from "@/lib/routes"
import { AutorespondersTab } from "./autoresponders-tab"
import { CustomFieldsTab } from "./custom-fields-tab"
import { HousekeepingTab } from "./housekeeping-tab"
import { ImportTab } from "./import-tab"
import { ListSettingsTab } from "./list-settings-tab"
import { SegmentsTab } from "./segments-tab"
import { SignupFormTab } from "./signup-form-tab"
import { SubscribersTab } from "./subscribers-tab"

const TABS = [
  { value: "subscribers", label: "Subscribers" },
  { value: "import", label: "Import" },
  { value: "fields", label: "Custom fields" },
  { value: "segments", label: "Segments" },
  { value: "autoresponders", label: "Autoresponders" },
  { value: "form", label: "Signup form" },
  { value: "housekeeping", label: "Housekeeping" },
  { value: "settings", label: "Settings" },
] as const

type TabValue = (typeof TABS)[number]["value"]

export function ListDetailView({ brandId, listId }: { brandId: string; listId: string }) {
  const router = useRouter()
  const pathname = usePathname()
  const searchParams = useSearchParams()
  const raw = searchParams.get("tab")
  const tab: TabValue = TABS.some((t) => t.value === raw) ? (raw as TabValue) : "subscribers"

  const setTab = (value: string) => {
    const params = new URLSearchParams(searchParams.toString())
    params.set("tab", value)
    if (value !== "subscribers") params.delete("subscriber")
    router.replace(`${pathname}?${params.toString()}`, { scroll: false })
  }

  const { data, isPending } = useSdkQuery("ListDetail", { id: listId })
  const list = data?.list
  const counts = list?.counts

  return (
    <PageBody>
      <SetBreadcrumbs
        items={[
          { label: list?.brand.name ?? "Brand", href: brandHref(brandId) },
          { label: "Lists", href: brandHref(brandId, "lists") },
          { label: list?.name ?? "List" },
        ]}
      />
      <PageHeader
        title={isPending ? <Skeleton className="h-8 w-56" /> : (list?.name ?? "List")}
        description={
          list && (
            <span className="flex flex-wrap items-center gap-1.5">
              <Badge variant="outline">{list.doubleOptIn ? "Double opt-in" : "Single opt-in"}</Badge>
              {list.hidden && <Badge variant="secondary">Hidden from preferences</Badge>}
              <span>{formatNumber(counts?.total)} contacts in total</span>
            </span>
          )
        }
        actions={
          <>
            <Button variant="outline" render={<a href={files.listSubscribersCsv(listId)} download />} nativeButton={false}>
              <DownloadIcon data-icon="inline-start" />
              Export
            </Button>
            <Button onClick={() => setTab("import")}>
              <UploadIcon data-icon="inline-start" />
              Import
            </Button>
          </>
        }
      />
      <KpiGrid>
        <KpiCard
          label="Active"
          value={formatNumber(counts?.active)}
          hint={counts ? `${formatPercent(ratio(counts.active, counts.total))} of all contacts` : undefined}
          loading={isPending}
        />
        <KpiCard
          label="Unconfirmed"
          value={formatNumber(counts?.unconfirmed)}
          hint="Waiting for double opt-in"
          loading={isPending}
        />
        <KpiCard
          label="Unsubscribed"
          value={formatNumber(counts?.unsubscribed)}
          hint={counts ? `${formatPercent(ratio(counts.unsubscribed, counts.total))} churn` : undefined}
          loading={isPending}
        />
        <KpiCard
          label="Bounced & complaints"
          value={formatNumber((counts?.bounced ?? 0) + (counts?.complained ?? 0))}
          hint={counts ? `${formatNumber(counts.softBounced)} soft bounces` : undefined}
          loading={isPending}
        />
      </KpiGrid>
      <Tabs value={tab} onValueChange={(v) => setTab(String(v))} className="gap-4">
        <ScrollArea className="w-full">
          <TabsList>
            {TABS.map((t) => (
              <TabsTrigger key={t.value} value={t.value}>
                {t.label}
              </TabsTrigger>
            ))}
          </TabsList>
          <ScrollBar orientation="horizontal" />
        </ScrollArea>
        <TabsContent value="subscribers">
          <SubscribersTab listId={listId} customFields={list?.customFields ?? []} />
        </TabsContent>
        <TabsContent value="import">
          <ImportTab listId={listId} />
        </TabsContent>
        <TabsContent value="fields">
          <CustomFieldsTab listId={listId} customFields={list?.customFields ?? []} loading={isPending} />
        </TabsContent>
        <TabsContent value="segments">
          <SegmentsTab listId={listId} />
        </TabsContent>
        <TabsContent value="autoresponders">
          <AutorespondersTab brandId={brandId} listId={listId} />
        </TabsContent>
        <TabsContent value="form">
          <SignupFormTab listId={listId} />
        </TabsContent>
        <TabsContent value="housekeeping">
          <HousekeepingTab brandId={brandId} listId={listId} />
        </TabsContent>
        <TabsContent value="settings">
          <ListSettingsTab brandId={brandId} listId={listId} />
        </TabsContent>
      </Tabs>
    </PageBody>
  )
}
