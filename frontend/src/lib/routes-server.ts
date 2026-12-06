export function brandHrefServer(brandId: string, path = ""): string {
  const suffix = path ? (path.startsWith("/") ? path : `/${path}`) : ""
  return `/b/${encodeURIComponent(brandId)}${suffix}`
}
