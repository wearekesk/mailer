"use client"

import * as React from "react"

import { PageBody, PageHeader } from "@/components/page-header"
import { SetBreadcrumbs } from "@/components/shell/breadcrumbs"
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs"
import { useSdkQuery } from "@/lib/graphql/hooks"
import { brandHref } from "@/lib/routes"
import { BlocklistPanel } from "./blocklist-panel"

export function DeliverabilityView({ brandId, initialTab }: { brandId: string; initialTab?: string }) {
  const [tab, setTab] = React.useState(initialTab === "domains" ? "domains" : "suppression")
  const brands = useSdkQuery("ShellBrands", undefined)
  const brandName = brands.data?.brands.nodes.find((b) => b.id === brandId)?.name ?? "Brand"

  return (
    <PageBody>
      <SetBreadcrumbs items={[{ label: brandName, href: brandHref(brandId) }, { label: "Deliverability" }]} />
      <PageHeader
        title="Deliverability"
        description="Keep your sender reputation healthy by blocking addresses and domains you must not email."
      />
      <Tabs
        value={tab}
        onValueChange={(v) => {
          setTab(v as string)
          const url = new URL(window.location.href)
          url.searchParams.set("tab", v as string)
          window.history.replaceState(null, "", url)
        }}
        className="gap-6"
      >
        <TabsList>
          <TabsTrigger value="suppression">Suppression list</TabsTrigger>
          <TabsTrigger value="domains">Blocked domains</TabsTrigger>
        </TabsList>
        <TabsContent value="suppression">
          <BlocklistPanel kind="suppression" brandId={brandId} />
        </TabsContent>
        <TabsContent value="domains">
          <BlocklistPanel kind="domain" brandId={brandId} />
        </TabsContent>
      </Tabs>
    </PageBody>
  )
}
