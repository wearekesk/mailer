"use client"

import * as React from "react"

import { SidebarInset, SidebarProvider } from "@/components/ui/sidebar"
import { AppSidebar } from "./app-sidebar"
import { BreadcrumbsProvider } from "./breadcrumbs"
import { MeProvider, type CurrentUser } from "./me-context"
import { SiteHeader } from "./site-header"

export function AppShell({
  me,
  defaultOpen,
  children,
}: {
  me: CurrentUser
  defaultOpen: boolean
  children: React.ReactNode
}) {
  return (
    <MeProvider me={me}>
      <BreadcrumbsProvider>
        <SidebarProvider defaultOpen={defaultOpen}>
          <AppSidebar />
          <SidebarInset>
            <SiteHeader />
            <div className="@container/main flex flex-1 flex-col">{children}</div>
          </SidebarInset>
        </SidebarProvider>
      </BreadcrumbsProvider>
    </MeProvider>
  )
}
