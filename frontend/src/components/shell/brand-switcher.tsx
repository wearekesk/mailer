"use client"

import * as React from "react"
import { usePathname } from "next/navigation"
import { CheckIcon, ChevronsUpDownIcon, LayoutGridIcon, PlusIcon } from "lucide-react"

import { Avatar, AvatarFallback, AvatarImage } from "@/components/ui/avatar"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuShortcut,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu"
import {
  SidebarMenu,
  SidebarMenuButton,
  SidebarMenuItem,
  SidebarMenuSkeleton,
  useSidebar,
} from "@/components/ui/sidebar"
import { initials } from "@/lib/format"
import { useSdkQuery } from "@/lib/graphql/hooks"
import { brandHref, useBrandId } from "@/lib/routes"
import { useAccess } from "./me-context"
import { useGuardedRouter } from "./navigation-guard"

export function BrandSwitcher() {
  const { isMobile } = useSidebar()
  const router = useGuardedRouter()
  const pathname = usePathname()
  const brandId = useBrandId()
  const access = useAccess()
  const { data, isPending } = useSdkQuery("ShellBrands", undefined)
  const brands = React.useMemo(() => data?.brands.nodes ?? [], [data])
  const active = brands.find((b) => b.id === brandId)

  const switchTo = React.useCallback(
    (id: string) => {
      // Keep the same section (e.g. /campaigns) when switching brands.
      const section = brandId ? pathname.split("/").slice(3, 4).join("/") : ""
      router.push(brandHref(id, section))
    },
    [brandId, pathname, router]
  )

  React.useEffect(() => {
    function onKeyDown(event: KeyboardEvent) {
      if (!(event.metaKey || event.ctrlKey) || event.shiftKey || event.altKey) return
      const n = Number(event.key)
      if (n >= 1 && n <= 9 && brands[n - 1]) {
        event.preventDefault()
        switchTo(brands[n - 1].id)
      }
    }
    window.addEventListener("keydown", onKeyDown)
    return () => window.removeEventListener("keydown", onKeyDown)
  }, [brands, switchTo])

  if (isPending) {
    return (
      <SidebarMenu>
        <SidebarMenuItem>
          <SidebarMenuSkeleton showIcon />
        </SidebarMenuItem>
      </SidebarMenu>
    )
  }

  return (
    <SidebarMenu>
      <SidebarMenuItem>
        <DropdownMenu>
          <DropdownMenuTrigger
            render={
              <SidebarMenuButton
                size="lg"
                className="data-open:bg-sidebar-accent data-open:text-sidebar-accent-foreground"
              />
            }
          >
            <Avatar className="rounded-lg">
              {active?.logoUrl && <AvatarImage src={active.logoUrl} alt={active.name} />}
              <AvatarFallback className="rounded-lg bg-sidebar-primary text-sidebar-primary-foreground">
                {active ? initials(active.name) : <LayoutGridIcon />}
              </AvatarFallback>
            </Avatar>
            <div className="grid flex-1 text-left text-sm leading-tight">
              <span className="truncate font-medium">{active?.name ?? "All brands"}</span>
              <span className="truncate text-xs text-muted-foreground">
                {active?.fromEmail ?? `${brands.length} brand${brands.length === 1 ? "" : "s"}`}
              </span>
            </div>
            <ChevronsUpDownIcon className="ml-auto" />
          </DropdownMenuTrigger>
          <DropdownMenuContent
            className="min-w-64"
            align="start"
            side={isMobile ? "bottom" : "right"}
            sideOffset={4}
          >
            <DropdownMenuGroup>
              <DropdownMenuLabel className="text-xs text-muted-foreground">Brands</DropdownMenuLabel>
              {brands.map((brand, index) => (
                <DropdownMenuItem key={brand.id} onClick={() => switchTo(brand.id)} className="gap-2 p-2">
                  <Avatar className="size-6 rounded-md">
                    {brand.logoUrl && <AvatarImage src={brand.logoUrl} alt={brand.name} />}
                    <AvatarFallback className="rounded-md text-xs">{initials(brand.name)}</AvatarFallback>
                  </Avatar>
                  <span className="truncate">{brand.name}</span>
                  {brand.id === brandId ? (
                    <CheckIcon className="ml-auto" />
                  ) : (
                    index < 9 && <DropdownMenuShortcut>⌘{index + 1}</DropdownMenuShortcut>
                  )}
                </DropdownMenuItem>
              ))}
            </DropdownMenuGroup>
            <DropdownMenuSeparator />
            <DropdownMenuGroup>
              <DropdownMenuItem onClick={() => router.push("/brands")} className="gap-2 p-2">
                <LayoutGridIcon />
                All brands
              </DropdownMenuItem>
              {access.isOwner && (
                <DropdownMenuItem onClick={() => router.push("/brands?new=1")} className="gap-2 p-2">
                  <PlusIcon />
                  New brand
                </DropdownMenuItem>
              )}
            </DropdownMenuGroup>
          </DropdownMenuContent>
        </DropdownMenu>
      </SidebarMenuItem>
    </SidebarMenu>
  )
}
