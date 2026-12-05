"use client"

import * as React from "react"
import Link from "next/link"

import {
  Breadcrumb,
  BreadcrumbItem,
  BreadcrumbLink,
  BreadcrumbList,
  BreadcrumbPage,
  BreadcrumbSeparator,
} from "@/components/ui/breadcrumb"

export interface Crumb {
  label: string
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

/** Render inside a page to set the header breadcrumbs. */
export function SetBreadcrumbs({ items }: { items: Crumb[] }) {
  const ctx = React.useContext(BreadcrumbsContext)
  const serialized = JSON.stringify(items)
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
            <React.Fragment key={`${crumb.label}-${index}`}>
              {index > 0 && <BreadcrumbSeparator className="hidden md:block" />}
              <BreadcrumbItem className={last ? undefined : "hidden md:block"}>
                {last || !crumb.href ? (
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
