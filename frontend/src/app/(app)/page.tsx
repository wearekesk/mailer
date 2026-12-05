import { redirect } from "next/navigation"

import { serverSdk } from "@/lib/graphql/server-sdk"
import { brandHrefServer } from "@/lib/routes-server"

export default async function HomePage() {
  const { me } = await (await serverSdk()).Me()
  // Brand-scoped users land straight in their brand.
  if (me?.brandScope) redirect(brandHrefServer(me.brandScope))
  redirect("/brands")
}
