"use client"

import Link from "next/link"
import { usePathname } from "next/navigation"
import {
  BuildingIcon,
  FileInputIcon,
  LayoutDashboardIcon,
  LayoutTemplateIcon,
  SendIcon,
  SettingsIcon,
  ShieldCheckIcon,
  UserCogIcon,
  UsersIcon,
  WorkflowIcon,
  type LucideIcon,
} from "lucide-react"

import {
  SidebarGroup,
  SidebarGroupLabel,
  SidebarMenu,
  SidebarMenuButton,
  SidebarMenuItem,
} from "@/components/ui/sidebar"
import { brandHref, useBrandId } from "@/lib/routes"
import { useAccess } from "./me-context"

interface NavItem {
  title: string
  href: string
  icon: LucideIcon
  exact?: boolean
  show: boolean
}

function NavGroup({ label, items }: { label: string; items: NavItem[] }) {
  const pathname = usePathname()
  const visible = items.filter((i) => i.show)
  if (!visible.length) return null
  return (
    <SidebarGroup>
      <SidebarGroupLabel>{label}</SidebarGroupLabel>
      <SidebarMenu>
        {visible.map((item) => {
          const active = item.exact ? pathname === item.href : pathname.startsWith(item.href)
          return (
            <SidebarMenuItem key={item.href}>
              <SidebarMenuButton
                tooltip={item.title}
                isActive={active}
                render={<Link href={item.href} />}
              >
                <item.icon />
                <span>{item.title}</span>
              </SidebarMenuButton>
            </SidebarMenuItem>
          )
        })}
      </SidebarMenu>
    </SidebarGroup>
  )
}

export function NavMain() {
  const brandId = useBrandId()
  const access = useAccess()

  if (!brandId) {
    return (
      <NavGroup
        label="Workspace"
        items={[
          { title: "Brands", href: "/brands", icon: BuildingIcon, show: true },
          { title: "Account", href: "/account", icon: UserCogIcon, show: true },
        ]}
      />
    )
  }

  const href = (p: string) => brandHref(brandId, p)
  return (
    <>
      <NavGroup
        label="Email"
        items={[
          { title: "Overview", href: href(""), icon: LayoutDashboardIcon, exact: true, show: true },
          { title: "Campaigns", href: href("campaigns"), icon: SendIcon, show: access.campaigns },
          { title: "Lists", href: href("lists"), icon: UsersIcon, show: access.lists },
          { title: "Forms", href: href("forms"), icon: FileInputIcon, show: access.forms },
          { title: "Templates", href: href("templates"), icon: LayoutTemplateIcon, show: access.templates },
          { title: "Automation", href: href("automation"), icon: WorkflowIcon, show: access.automation },
        ]}
      />
      <NavGroup
        label="Brand"
        items={[
          {
            title: "Deliverability",
            href: href("deliverability"),
            icon: ShieldCheckIcon,
            show: access.deliverability,
          },
          { title: "Settings", href: href("settings"), icon: SettingsIcon, show: access.settings },
        ]}
      />
    </>
  )
}
