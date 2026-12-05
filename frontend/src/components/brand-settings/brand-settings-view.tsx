"use client"

import * as React from "react"
import { LockIcon } from "lucide-react"

import { PageBody, PageHeader } from "@/components/page-header"
import { SetBreadcrumbs } from "@/components/shell/breadcrumbs"
import { useAccess } from "@/components/shell/me-context"
import {
  Empty,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "@/components/ui/empty"
import { Skeleton } from "@/components/ui/skeleton"
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs"
import { useSdkQuery } from "@/lib/graphql/hooks"
import { brandHref } from "@/lib/routes"
import { BrandingTab } from "./branding-tab"
import { GeneralTab } from "./general-tab"
import { SendingTab } from "./sending-tab"
import { TeamTab } from "./team-tab"

const TABS = ["general", "sending", "team", "branding"] as const
type Tab = (typeof TABS)[number]

export function BrandSettingsView({ brandId, initialTab }: { brandId: string; initialTab?: string }) {
  const access = useAccess()
  const [tab, setTab] = React.useState<Tab>(
    TABS.includes(initialTab as Tab) ? (initialTab as Tab) : "general"
  )
  const { data, isPending } = useSdkQuery("BrandSettings", { id: brandId }, { enabled: access.settings })
  const brand = data?.brand

  if (!access.settings) {
    return (
      <PageBody>
        <Empty className="border">
          <EmptyHeader>
            <EmptyMedia variant="icon">
              <LockIcon />
            </EmptyMedia>
            <EmptyTitle>Only the account owner can change brand settings</EmptyTitle>
            <EmptyDescription>Ask the owner of this Mailer installation for help.</EmptyDescription>
          </EmptyHeader>
        </Empty>
      </PageBody>
    )
  }

  function changeTab(value: Tab) {
    setTab(value)
    const url = new URL(window.location.href)
    url.searchParams.set("tab", value)
    window.history.replaceState(null, "", url)
  }

  return (
    <PageBody>
      <SetBreadcrumbs
        items={[{ label: brand?.name ?? "Brand", href: brandHref(brandId) }, { label: "Settings" }]}
      />
      <PageHeader title="Brand settings" description="Sender identity, delivery, team access and branding." />
      {isPending || !brand ? (
        <div className="flex flex-col gap-4">
          <Skeleton className="h-9 w-80" />
          <Skeleton className="h-96 rounded-xl" />
        </div>
      ) : (
        <Tabs value={tab} onValueChange={(v) => changeTab(v as Tab)} className="gap-6">
          <TabsList>
            <TabsTrigger value="general">General</TabsTrigger>
            <TabsTrigger value="sending">Sending</TabsTrigger>
            <TabsTrigger value="team">Team</TabsTrigger>
            <TabsTrigger value="branding">Branding</TabsTrigger>
          </TabsList>
          <TabsContent value="general">
            <GeneralTab brand={brand} />
          </TabsContent>
          <TabsContent value="sending">
            <SendingTab brand={brand} />
          </TabsContent>
          <TabsContent value="team">
            <TeamTab brand={brand} />
          </TabsContent>
          <TabsContent value="branding">
            <BrandingTab brand={brand} />
          </TabsContent>
        </Tabs>
      )}
    </PageBody>
  )
}
