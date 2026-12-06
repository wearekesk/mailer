"use client"

import * as React from "react"
import Link from "next/link"

import { Skeleton } from "@/components/ui/skeleton"
import { useSdkQuery } from "@/lib/graphql/hooks"
import { brandHref } from "@/lib/routes"
import {
  Breadcrumb,
  BreadcrumbItem,
  BreadcrumbLink,
  BreadcrumbList,
  BreadcrumbPage,
  BreadcrumbSeparator,
} from "@/components/ui/breadcrumb"

export interface Crumb {
  /** `null` while the name is loading (renders a skeleton). */
  label: string | null
  href?: string
}

const BreadcrumbsContext = React.createContext<{
  crumbs: Crumb[]
  setCrumbs: (crumbs: Crumb[]) => void
} | null>(null)

export function BreadcrumbsProvider({ children }: { children: React.ReactNode }) {
  const [crumbs, setCrumbs] = React.useState<Crumb[]>([])
  const value = React.useMemo(() => ({ crumbs, setCrumbs }), [crumbs])
  return <BreadcrumbsContext.Provider value={value}>{children}</BreadcrumbsContext.Provider>
}

/**
 * Render inside a page to set the header breadcrumbs. Pass `brandId` to
 * prefix the brand crumb (named from the shell's brand list).
 */
export function SetBreadcrumbs({ items, brandId }: { items: Crumb[]; brandId?: string }) {
  const ctx = React.useContext(BreadcrumbsContext)
  const brandCrumb = useBrandCrumb(brandId)
  const serialized = JSON.stringify(brandId ? [brandCrumb, ...items] : items)
  React.useEffect(() => {
    ctx?.setCrumbs(JSON.parse(serialized) as Crumb[])
  }, [ctx?.setCrumbs, serialized]) // eslint-disable-line react-hooks/exhaustive-deps
  return null
}

export function HeaderBreadcrumbs() {
  const ctx = React.useContext(BreadcrumbsContext)
  const crumbs = ctx?.crumbs ?? []
  if (!crumbs.length) return null
  return (
    <Breadcrumb>
      <BreadcrumbList>
        {crumbs.map((crumb, index) => {
          const last = index === crumbs.length - 1
          return (
            <React.Fragment key={index}>
              {index > 0 && <BreadcrumbSeparator className="hidden md:block" />}
              <BreadcrumbItem className={last ? undefined : "hidden md:block"}>
                {crumb.label === null ? (
                  <Skeleton className="h-4 w-24" />
                ) : last || !crumb.href ? (
                  <BreadcrumbPage className="max-w-48 truncate">{crumb.label}</BreadcrumbPage>
                ) : (
                  <BreadcrumbLink render={<Link href={crumb.href} />}>{crumb.label}</BreadcrumbLink>
                )}
              </BreadcrumbItem>
            </React.Fragment>
          )
        })}
      </BreadcrumbList>
    </Breadcrumb>
  )
}

/**
 * The brand crumb, named from the shell's brand list (already loaded by the
 * brand switcher), so it never depends on the page's own query.
 */
function useBrandCrumb(brandId?: string): Crumb {
  const { data } = useSdkQuery("ShellBrands", undefined, { enabled: !!brandId })
  const name = data?.brands.nodes.find((b) => b.id === brandId)?.name ?? null
  return { label: name, href: brandId ? brandHref(brandId) : undefined }
}
