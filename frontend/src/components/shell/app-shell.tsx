"use client"

import * as React from "react"

import { SidebarInset, SidebarProvider } from "@/components/ui/sidebar"
import { AppSidebar } from "./app-sidebar"
import { BreadcrumbsProvider } from "./breadcrumbs"
import { MeProvider, type CurrentUser } from "./me-context"
import { NavigationGuardProvider } from "./navigation-guard"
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
      <NavigationGuardProvider>
      <BreadcrumbsProvider>
        <SidebarProvider defaultOpen={defaultOpen}>
          <AppSidebar />
          <SidebarInset>
            <SiteHeader />
            {/* Query container for KPI grids. Dropped on editor pages: `container-type` makes this
                the containing block for the Templatical editor's fixed dialogs, which then clip. */}
            <div className="@container/main flex flex-1 flex-col has-[.email-editor]:[container-type:normal]">
              {children}
            </div>
          </SidebarInset>
        </SidebarProvider>
      </BreadcrumbsProvider>
      </NavigationGuardProvider>
    </MeProvider>
  )
}
