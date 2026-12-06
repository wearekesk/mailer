"use client"

import { useRouter } from "next/navigation"

import { PageBody } from "@/components/page-header"
import { SetBreadcrumbs } from "@/components/shell/breadcrumbs"
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { brandHref } from "@/lib/routes"
import { NewTemplateForm } from "./new-template-dialog"

export function NewTemplatePage({ brandId }: { brandId: string }) {
  const router = useRouter()
  return (
    <PageBody className="max-w-xl">
      <SetBreadcrumbs brandId={brandId}
        items={[{ label: "Templates", href: brandHref(brandId, "templates") }, { label: "New template" }]}
      />
      <Card>
        <CardHeader>
          <CardTitle>New template</CardTitle>
          <CardDescription>Name it, then design it in the drag-and-drop editor.</CardDescription>
        </CardHeader>
        <CardContent>
          <NewTemplateForm brandId={brandId} onCancel={() => router.push(brandHref(brandId, "templates"))} />
        </CardContent>
      </Card>
    </PageBody>
  )
}
