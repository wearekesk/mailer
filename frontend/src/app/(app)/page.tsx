import { redirect } from "next/navigation"

import { serverSdk } from "@/lib/graphql/server-sdk"
import { brandHrefServer } from "@/lib/routes-server"

export default async function HomePage() {
  const { me } = await (await serverSdk()).Me()
  // Someone with access to exactly one brand lands straight in it.
  if (me?.brandScope?.length === 1) redirect(brandHrefServer(me.brandScope[0]))
  redirect("/brands")
}
