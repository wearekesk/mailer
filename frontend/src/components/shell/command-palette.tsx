"use client"

import * as React from "react"
import { useTheme } from "next-themes"
import {
  BuildingIcon,
  FileInputIcon,
  FileTextIcon,
  FilterIcon,
  LayoutDashboardIcon,
  LayoutTemplateIcon,
  MoonIcon,
  PlusIcon,
  SearchIcon,
  SendIcon,
  SettingsIcon,
  ShieldCheckIcon,
  SunIcon,
  UserCogIcon,
  UserIcon,
  UsersIcon,
  WorkflowIcon,
  type LucideIcon,
} from "lucide-react"

import { Button } from "@/components/ui/button"
import {
  Command,
  CommandDialog,
  CommandEmpty,
  CommandGroup,
  CommandInput,
  CommandItem,
  CommandList,
  CommandSeparator,
  CommandShortcut,
} from "@/components/ui/command"
import { Kbd, KbdGroup } from "@/components/ui/kbd"
import { canEditForms } from "@/components/forms/form-utils"
import { Spinner } from "@/components/ui/spinner"
import type { SearchHitKind } from "@/gql/sdk"
import { useSdkQuery } from "@/lib/graphql/hooks"
import { brandHref, useBrandId } from "@/lib/routes"
import { useAccess } from "./me-context"
import { useGuardedRouter } from "./navigation-guard"

const KIND_ICON: Record<SearchHitKind, LucideIcon> = {
  BRAND: BuildingIcon,
  LIST: UsersIcon,
  CAMPAIGN: SendIcon,
  TEMPLATE: LayoutTemplateIcon,
  SEGMENT: FilterIcon,
  SUBSCRIBER: UserIcon,
}

function hitHref(hit: { kind: SearchHitKind; id: string; brandId: string; listId?: string | null }) {
  switch (hit.kind) {
    case "BRAND":
      return brandHref(hit.id)
    case "LIST":
      return brandHref(hit.brandId, `lists/${encodeURIComponent(hit.id)}`)
    case "CAMPAIGN":
      return brandHref(hit.brandId, `campaigns/${encodeURIComponent(hit.id)}`)
    case "TEMPLATE":
      return brandHref(hit.brandId, `templates/${encodeURIComponent(hit.id)}/edit`)
    case "SEGMENT":
      return hit.listId
        ? brandHref(hit.brandId, `lists/${encodeURIComponent(hit.listId)}?tab=segments`)
        : brandHref(hit.brandId, "lists")
    case "SUBSCRIBER":
      return hit.listId
        ? brandHref(
            hit.brandId,
            `lists/${encodeURIComponent(hit.listId)}?subscriber=${encodeURIComponent(hit.id)}`
          )
        : brandHref(hit.brandId, "lists")
  }
}

function useDebounced<T>(value: T, delay = 200) {
  const [debounced, setDebounced] = React.useState(value)
  React.useEffect(() => {
    const id = setTimeout(() => setDebounced(value), delay)
    return () => clearTimeout(id)
  }, [value, delay])
  return debounced
}

interface Action {
  label: string
  icon: LucideIcon
  href?: string
  run?: () => void
  shortcut?: string
}

export function CommandPalette() {
  const [open, setOpen] = React.useState(false)
  const [query, setQuery] = React.useState("")
  const debounced = useDebounced(query.trim())
  const router = useGuardedRouter()
  const brandId = useBrandId()
  const access = useAccess()
  const { setTheme, resolvedTheme } = useTheme()

  React.useEffect(() => {
    function onKeyDown(event: KeyboardEvent) {
      if (event.key.toLowerCase() === "k" && (event.metaKey || event.ctrlKey)) {
        event.preventDefault()
        setOpen((o) => !o)
      }
    }
    window.addEventListener("keydown", onKeyDown)
    return () => window.removeEventListener("keydown", onKeyDown)
  }, [])

  const brands = useSdkQuery("ShellBrands", undefined, { enabled: open })
  const search = useSdkQuery(
    "Search",
    { query: debounced, first: 12 },
    { enabled: open && debounced.length >= 2, placeholderData: (prev) => prev }
  )

  const navigation: Action[] = brandId
    ? [
        { label: "Overview", icon: LayoutDashboardIcon, href: brandHref(brandId) },
        ...(access.campaigns
          ? [{ label: "Campaigns", icon: SendIcon, href: brandHref(brandId, "campaigns") }]
          : []),
        ...(access.lists ? [{ label: "Lists", icon: UsersIcon, href: brandHref(brandId, "lists") }] : []),
        ...(access.forms ? [{ label: "Forms", icon: FileInputIcon, href: brandHref(brandId, "forms") }] : []),
        ...(access.templates
          ? [{ label: "Templates", icon: LayoutTemplateIcon, href: brandHref(brandId, "templates") }]
          : []),
        ...(access.automation
          ? [{ label: "Automation", icon: WorkflowIcon, href: brandHref(brandId, "automation") }]
          : []),
        ...(access.deliverability
          ? [{ label: "Deliverability", icon: ShieldCheckIcon, href: brandHref(brandId, "deliverability") }]
          : []),
        ...(access.settings
          ? [{ label: "Brand settings", icon: SettingsIcon, href: brandHref(brandId, "settings") }]
          : []),
      ]
    : [{ label: "All brands", icon: BuildingIcon, href: "/brands" }]

  const actions: Action[] = [
    ...(brandId && access.writeCampaigns
      ? [{ label: "New campaign", icon: PlusIcon, href: brandHref(brandId, "campaigns/new") }]
      : []),
    ...(brandId && access.writeLists
      ? [{ label: "New list", icon: PlusIcon, href: brandHref(brandId, "lists?new=1") }]
      : []),
    ...(brandId && canEditForms(access)
      ? [{ label: "New form", icon: PlusIcon, href: brandHref(brandId, "forms?new=1") }]
      : []),
    ...(brandId && access.writeTemplates
      ? [{ label: "New template", icon: FileTextIcon, href: brandHref(brandId, "templates/new") }]
      : []),
    { label: "Account settings", icon: UserCogIcon, href: "/account" },
    {
      label: resolvedTheme === "dark" ? "Switch to light theme" : "Switch to dark theme",
      icon: resolvedTheme === "dark" ? SunIcon : MoonIcon,
      run: () => setTheme(resolvedTheme === "dark" ? "light" : "dark"),
    },
  ]

  const q = query.trim().toLowerCase()
  const matches = (label: string) => !q || label.toLowerCase().includes(q)

  function go(action: Action) {
    setOpen(false)
    setQuery("")
    if (action.run) action.run()
    else if (action.href) router.push(action.href)
  }

  const brandItems = (brands.data?.brands.nodes ?? []).filter((b) => matches(b.name))
  const hits = debounced.length >= 2 ? (search.data?.search ?? []) : []

  return (
    <>
      <Button
        variant="outline"
        size="sm"
        className="hidden w-56 justify-start text-muted-foreground md:flex"
        onClick={() => setOpen(true)}
      >
        <SearchIcon data-icon="inline-start" />
        Search…
        <KbdGroup className="ml-auto">
          <Kbd>⌘</Kbd>
          <Kbd>K</Kbd>
        </KbdGroup>
      </Button>
      <Button
        variant="ghost"
        size="icon"
        className="md:hidden"
        onClick={() => setOpen(true)}
        aria-label="Search"
      >
        <SearchIcon />
      </Button>
      <CommandDialog
        open={open}
        onOpenChange={setOpen}
        title="Search"
        description="Jump to a brand, list, campaign or action"
      >
        <Command shouldFilter={false}>
          <CommandInput
            placeholder="Search brands, lists, campaigns, subscribers…"
            value={query}
            onValueChange={setQuery}
          />
          <CommandList>
            <CommandEmpty>
              {search.isFetching ? <Spinner className="mx-auto" /> : "No results found."}
            </CommandEmpty>
            {hits.length > 0 && (
              <CommandGroup heading="Results">
                {hits.map((hit) => {
                  const Icon = KIND_ICON[hit.kind]
                  return (
                    <CommandItem
                      key={`${hit.kind}-${hit.id}`}
                      value={`${hit.kind}-${hit.id}`}
                      onSelect={() => go({ label: hit.title, icon: Icon, href: hitHref(hit) })}
                    >
                      <Icon />
                      <span className="truncate">{hit.title}</span>
                      {hit.subtitle && (
                        <span className="truncate text-muted-foreground">{hit.subtitle}</span>
                      )}
                    </CommandItem>
                  )
                })}
              </CommandGroup>
            )}
            {navigation.some((a) => matches(a.label)) && (
              <CommandGroup heading="Go to">
                {navigation.filter((a) => matches(a.label)).map((action) => (
                  <CommandItem key={action.label} value={`nav-${action.label}`} onSelect={() => go(action)}>
                    <action.icon />
                    {action.label}
                  </CommandItem>
                ))}
              </CommandGroup>
            )}
            {brandItems.length > 0 && (
              <>
                <CommandSeparator />
                <CommandGroup heading="Brands">
                  {brandItems.map((brand, index) => (
                    <CommandItem
                      key={brand.id}
                      value={`brand-${brand.id}`}
                      onSelect={() => go({ label: brand.name, icon: BuildingIcon, href: brandHref(brand.id) })}
                    >
                      <BuildingIcon />
                      {brand.name}
                      {index < 9 && <CommandShortcut>⌘{index + 1}</CommandShortcut>}
                    </CommandItem>
                  ))}
                </CommandGroup>
              </>
            )}
            {actions.some((a) => matches(a.label)) && (
              <>
                <CommandSeparator />
                <CommandGroup heading="Actions">
                  {actions.filter((a) => matches(a.label)).map((action) => (
                    <CommandItem key={action.label} value={`action-${action.label}`} onSelect={() => go(action)}>
                      <action.icon />
                      {action.label}
                    </CommandItem>
                  ))}
                </CommandGroup>
              </>
            )}
          </CommandList>
        </Command>
      </CommandDialog>
    </>
  )
}
