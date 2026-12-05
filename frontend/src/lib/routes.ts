"use client"

import { useParams } from "next/navigation"

/** Current brand id from the `/b/[brand]` segment. */
export function useBrandId(): string | undefined {
  const params = useParams<{ brand?: string }>()
  return params.brand ? decodeURIComponent(params.brand) : undefined
}

/** Current brand id; throws when used outside `/b/[brand]`. */
export function useRequiredBrandId(): string {
  const id = useBrandId()
  if (!id) throw new Error("useRequiredBrandId used outside /b/[brand]")
  return id
}

export function brandHref(brandId: string, path = ""): string {
  const suffix = path ? (path.startsWith("/") ? path : `/${path}`) : ""
  return `/b/${encodeURIComponent(brandId)}${suffix}`
}
