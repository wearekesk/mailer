"use client"

import * as React from "react"
import Link from "next/link"
import { useRouter } from "next/navigation"
import {
  BuildingIcon,
  CopyIcon,
  EllipsisIcon,
  ListIcon,
  MailIcon,
  PlusIcon,
  SearchIcon,
  SendIcon,
  SettingsIcon,
  Trash2Icon,
  UsersIcon,
} from "lucide-react"

import { ConfirmDialog } from "@/components/confirm-dialog"
import { PageBody, PageHeader } from "@/components/page-header"
import { SetBreadcrumbs } from "@/components/shell/breadcrumbs"
import { useAccess } from "@/components/shell/me-context"
import { Avatar, AvatarFallback, AvatarImage } from "@/components/ui/avatar"
import { Button } from "@/components/ui/button"
import {
  Card,
  CardAction,
  CardContent,
  CardDescription,
  CardFooter,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu"
import {
  Empty,
  EmptyContent,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "@/components/ui/empty"
import { InputGroup, InputGroupAddon, InputGroupInput } from "@/components/ui/input-group"
import { Skeleton } from "@/components/ui/skeleton"
import type { BrandsOverviewQuery } from "@/gql/sdk"
import { formatCompact, formatNumber, initials } from "@/lib/format"
import { useSdkMutation, useSdkQuery } from "@/lib/graphql/hooks"
import { brandHref } from "@/lib/routes"
import { NewBrandDialog } from "./new-brand-dialog"

type BrandCardData = BrandsOverviewQuery["brands"]["nodes"][number]

function Stat({ icon: Icon, label, value }: { icon: typeof UsersIcon; label: string; value: number }) {
  return (
    <div className="flex flex-col gap-1">
      <span className="flex items-center gap-1.5 text-xs text-muted-foreground">
        <Icon className="size-3.5" />
        {label}
      </span>
      <span className="text-lg font-semibold tabular-nums" title={formatNumber(value)}>
        {formatCompact(value)}
      </span>
    </div>
  )
}

function BrandCard({ brand, canManage }: { brand: BrandCardData; canManage: boolean }) {
  const router = useRouter()
  const [confirmDelete, setConfirmDelete] = React.useState(false)
  const duplicate = useSdkMutation("BrandsDuplicate", {
    invalidate: ["ShellBrands", "BrandsOverview"],
    successMessage: (d) => `Duplicated as “${d.duplicateBrand.name}”`,
  })
  const remove = useSdkMutation("BrandsDelete", {
    invalidate: ["ShellBrands", "BrandsOverview"],
    successMessage: `“${brand.name}” deleted`,
  })

  return (
    <Card className="transition-shadow hover:shadow-md">
      <CardHeader>
        <div className="flex min-w-0 items-center gap-3">
          <Avatar className="size-10 rounded-lg">
            {brand.logoUrl && <AvatarImage src={brand.logoUrl} alt={brand.name} />}
            <AvatarFallback className="rounded-lg">{initials(brand.name)}</AvatarFallback>
          </Avatar>
          <div className="flex min-w-0 flex-col gap-0.5">
            <CardTitle className="truncate">
              <Link href={brandHref(brand.id)} className="hover:underline">
                {brand.name}
              </Link>
            </CardTitle>
            <CardDescription className="truncate">
              {brand.fromEmail ?? "No sender configured"}
            </CardDescription>
          </div>
        </div>
        {canManage && (
          <CardAction>
            <DropdownMenu>
              <DropdownMenuTrigger
                render={<Button variant="ghost" size="icon-sm" aria-label={`Actions for ${brand.name}`} />}
              >
                <EllipsisIcon />
              </DropdownMenuTrigger>
              <DropdownMenuContent align="end">
                <DropdownMenuGroup>
                  <DropdownMenuItem onClick={() => router.push(brandHref(brand.id, "settings"))}>
                    <SettingsIcon />
                    Settings
                  </DropdownMenuItem>
                  <DropdownMenuItem onClick={() => duplicate.mutate({ id: brand.id })}>
                    <CopyIcon />
                    Duplicate
                  </DropdownMenuItem>
                </DropdownMenuGroup>
                <DropdownMenuSeparator />
                <DropdownMenuGroup>
                  <DropdownMenuItem variant="destructive" onClick={() => setConfirmDelete(true)}>
                    <Trash2Icon />
                    Delete
                  </DropdownMenuItem>
                </DropdownMenuGroup>
              </DropdownMenuContent>
            </DropdownMenu>
          </CardAction>
        )}
      </CardHeader>
      <CardContent className="grid grid-cols-2 gap-4 sm:grid-cols-4">
        <Stat icon={ListIcon} label="Lists" value={brand.stats.listCount} />
        <Stat icon={UsersIcon} label="Subscribers" value={brand.stats.subscriberCount} />
        <Stat icon={SendIcon} label="Campaigns" value={brand.stats.campaignCount} />
        <Stat icon={MailIcon} label="Sent 30d" value={brand.stats.sentLast30Days} />
      </CardContent>
      <CardFooter>
        <Button variant="outline" size="sm" className="w-full" render={<Link href={brandHref(brand.id)} />} nativeButton={false}>
          Open brand
        </Button>
      </CardFooter>
      <ConfirmDialog
        open={confirmDelete}
        onOpenChange={setConfirmDelete}
        title={`Delete “${brand.name}”?`}
        description="This permanently deletes the brand with all of its lists, subscribers, campaigns, templates and reports."
        confirmLabel="Delete brand"
        onConfirm={() => remove.mutateAsync({ id: brand.id })}
      />
    </Card>
  )
}

export function BrandsOverview({ openNew }: { openNew: boolean }) {
  const access = useAccess()
  const [newOpen, setNewOpen] = React.useState(openNew && access.createBrands)
  const [search, setSearch] = React.useState("")
  const { data, isPending } = useSdkQuery("BrandsOverview", undefined)
  const brands = data?.brands.nodes ?? []
  const q = search.trim().toLowerCase()
  const filtered = q
    ? brands.filter((b) => b.name.toLowerCase().includes(q) || b.fromEmail?.toLowerCase().includes(q))
    : brands

  return (
    <PageBody>
      <SetBreadcrumbs items={[{ label: "Brands" }]} />
      <PageHeader
        title="Brands"
        description="Each brand has its own sender identity, lists, campaigns and templates."
        actions={
          <>
            {brands.length > 3 && (
              <InputGroup className="w-56">
                <InputGroupInput
                  placeholder="Filter brands…"
                  value={search}
                  onChange={(e) => setSearch(e.target.value)}
                  aria-label="Filter brands"
                />
                <InputGroupAddon>
                  <SearchIcon />
                </InputGroupAddon>
              </InputGroup>
            )}
            {access.createBrands && (
              <Button onClick={() => setNewOpen(true)}>
                <PlusIcon data-icon="inline-start" />
                New brand
              </Button>
            )}
          </>
        }
      />
      {isPending ? (
        <div className="grid gap-4 md:grid-cols-2 xl:grid-cols-3">
          {Array.from({ length: 3 }).map((_, i) => (
            <Skeleton key={i} className="h-56 rounded-xl" />
          ))}
        </div>
      ) : brands.length === 0 ? (
        <Empty className="border">
          <EmptyHeader>
            <EmptyMedia variant="icon">
              <BuildingIcon />
            </EmptyMedia>
            <EmptyTitle>Create your first brand</EmptyTitle>
            <EmptyDescription>
              Brands hold your sender identity. Add one to start building lists and sending campaigns.
            </EmptyDescription>
          </EmptyHeader>
          {access.createBrands && (
            <EmptyContent>
              <Button onClick={() => setNewOpen(true)}>
                <PlusIcon data-icon="inline-start" />
                New brand
              </Button>
            </EmptyContent>
          )}
        </Empty>
      ) : (
        <div className="grid gap-4 md:grid-cols-2 xl:grid-cols-3">
          {filtered.map((brand) => (
            <BrandCard key={brand.id} brand={brand} canManage={access.createBrands} />
          ))}
        </div>
      )}
      {access.createBrands && <NewBrandDialog open={newOpen} onOpenChange={setNewOpen} />}
    </PageBody>
  )
}
