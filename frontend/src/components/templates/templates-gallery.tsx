"use client"

import * as React from "react"
import Link from "next/link"
import { useAccess } from "@/components/shell/me-context"
import { useRouter } from "next/navigation"
import {
  CopyIcon,
  EllipsisVerticalIcon,
  LayoutTemplateIcon,
  PencilIcon,

  SearchIcon,
  SendIcon,
  Trash2Icon,
} from "lucide-react"

import { ConfirmDialog } from "@/components/confirm-dialog"
import { CursorPagination, useCursorPagination } from "@/components/data-table/cursor-pagination"
import { PageBody, PageHeader } from "@/components/page-header"
import { SetBreadcrumbs } from "@/components/shell/breadcrumbs"
import { AspectRatio } from "@/components/ui/aspect-ratio"
import { Button } from "@/components/ui/button"
import { Card, CardAction, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "@/components/ui/card"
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
import type { TemplateCardFieldsFragment } from "@/gql/sdk"
import { useDebouncedValue } from "@/components/campaigns/use-debounced"
import { formatRelative } from "@/lib/format"
import { useSdkMutation, useSdkQuery } from "@/lib/graphql/hooks"
import { sdk } from "@/lib/graphql/sdk"
import { brandHref } from "@/lib/routes"
import { NewTemplateDialog } from "./new-template-dialog"

const PAGE_SIZE = 24

/** Scaled, non-interactive render of the template's HTML preview. */
function TemplateThumbnail({ src, title }: { src: string; title: string }) {
  return (
    <AspectRatio ratio={4 / 5} className="overflow-hidden rounded-lg border bg-muted">
      <iframe
        src={src}
        title={`${title} preview`}
        loading="lazy"
        sandbox=""
        tabIndex={-1}
        className="pointer-events-none h-[250%] w-[250%] origin-top-left scale-[0.4] border-0 bg-background"
      />
    </AspectRatio>
  )
}

export function TemplatesGallery({ brandId }: { brandId: string }) {
  const access = useAccess()
  const router = useRouter()
  const [search, setSearch] = React.useState("")
  const debounced = useDebouncedValue(search.trim())
  const pagination = useCursorPagination(PAGE_SIZE)
  const { reset } = pagination
  React.useEffect(() => reset(), [debounced, reset])

  const { data, isPending } = useSdkQuery("TemplatesGallery", {
    brandId,
    ...pagination.variables,
    search: debounced || undefined,
  })
  const connection = data?.brand?.templates
  const templates = connection?.nodes ?? []

  const [deleting, setDeleting] = React.useState<TemplateCardFieldsFragment | null>(null)
  const duplicate = useSdkMutation("TemplatesDuplicate", {
    invalidate: ["TemplatesGallery"],
    successMessage: "Template duplicated",
  })
  const remove = useSdkMutation("TemplatesDelete", {
    invalidate: ["TemplatesGallery"],
    successMessage: "Template deleted",
  })
  const useInCampaign = useSdkMutation("TemplatesUseInCampaign", {
    invalidate: ["CampaignList", "DashboardOverview"],
    onSuccess: (res) => router.push(brandHref(brandId, `campaigns/${encodeURIComponent(res.createCampaign.id)}/edit?step=details`)),
  })

  async function startCampaign(template: TemplateCardFieldsFragment) {
    const defaults = await sdk().TemplatesBrandDefaults({ brandId })
    const brand = defaults.brand
    useInCampaign.mutate({
      brandId,
      input: {
        title: template.name,
        subject: template.name,
        fromName: brand?.fromName ?? "",
        fromEmail: brand?.fromEmail ?? "",
        replyTo: brand?.replyTo ?? brand?.fromEmail ?? "",
        templateId: template.id,
      },
    })
  }

  const editHref = (id: string) => brandHref(brandId, `templates/${encodeURIComponent(id)}/edit`)

  return (
    <PageBody>
      <SetBreadcrumbs brandId={brandId}
        items={[
          { label: "Templates" },
        ]}
      />
      <PageHeader
        title="Templates"
        description="Reusable email designs. Start a campaign from any template."
        actions={access.writeTemplates && <NewTemplateDialog brandId={brandId} />}
      />
      <InputGroup className="max-w-sm">
        <InputGroupInput
          placeholder="Search templates…"
          value={search}
          onChange={(event) => setSearch(event.target.value)}
          aria-label="Search templates"
        />
        <InputGroupAddon>
          <SearchIcon />
        </InputGroupAddon>
      </InputGroup>

      {isPending ? (
        <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
          {Array.from({ length: 8 }).map((_, i) => (
            <Skeleton key={i} className="aspect-[4/5] rounded-xl" />
          ))}
        </div>
      ) : templates.length === 0 ? (
        <Empty className="border">
          <EmptyHeader>
            <EmptyMedia variant="icon">
              <LayoutTemplateIcon />
            </EmptyMedia>
            <EmptyTitle>{debounced ? "No matching templates" : "No templates yet"}</EmptyTitle>
            <EmptyDescription>
              {debounced
                ? "Try a different search."
                : "Design an email once and reuse it for every campaign."}
            </EmptyDescription>
          </EmptyHeader>
          {!debounced && access.writeTemplates && (
            <EmptyContent>
              <NewTemplateDialog brandId={brandId} />
            </EmptyContent>
          )}
        </Empty>
      ) : (
        <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
          {templates.map((template) => (
            <Card key={template.id} className="group/template">
              <CardHeader>
                <CardTitle className="truncate">
                  <Link href={editHref(template.id)} className="hover:underline">
                    {template.name}
                  </Link>
                </CardTitle>
                <CardDescription>
                  {template.updatedAt ? `Edited ${formatRelative(template.updatedAt)}` : "Template"}
                </CardDescription>
                <CardAction>
                  <DropdownMenu>
                    <DropdownMenuTrigger
                      render={<Button variant="ghost" size="icon-sm" aria-label="Template actions" />}
                    >
                      <EllipsisVerticalIcon />
                    </DropdownMenuTrigger>
                    <DropdownMenuContent align="end">
                      <DropdownMenuGroup>
                        <DropdownMenuItem render={<Link href={editHref(template.id)} />}>
                          <PencilIcon />
                          Edit design
                        </DropdownMenuItem>
                        <DropdownMenuItem onClick={() => void startCampaign(template)}>
                          <SendIcon />
                          Use in campaign
                        </DropdownMenuItem>
                        <DropdownMenuItem onClick={() => duplicate.mutate({ id: template.id })}>
                          <CopyIcon />
                          Duplicate
                        </DropdownMenuItem>
                      </DropdownMenuGroup>
                      <DropdownMenuSeparator />
                      <DropdownMenuGroup>
                        <DropdownMenuItem variant="destructive" onClick={() => setDeleting(template)}>
                          <Trash2Icon />
                          Delete
                        </DropdownMenuItem>
                      </DropdownMenuGroup>
                    </DropdownMenuContent>
                  </DropdownMenu>
                </CardAction>
              </CardHeader>
              <CardContent>
                <Link href={editHref(template.id)} aria-label={`Edit ${template.name}`}>
                  <TemplateThumbnail src={template.previewUrl} title={template.name} />
                </Link>
              </CardContent>
              <CardFooter className="gap-2">
                <Button variant="outline" size="sm" render={<Link href={editHref(template.id)} />} nativeButton={false}>
                  <PencilIcon data-icon="inline-start" />
                  Edit
                </Button>
                <Button
                  size="sm"
                  onClick={() => void startCampaign(template)}
                  disabled={useInCampaign.isPending}
                >
                  <SendIcon data-icon="inline-start" />
                  Use in campaign
                </Button>
              </CardFooter>
            </Card>
          ))}
        </div>
      )}

      {connection && connection.totalCount > PAGE_SIZE && (
        <CursorPagination
          pageInfo={connection.pageInfo}
          totalCount={connection.totalCount}
          page={pagination.page}
          pageSize={PAGE_SIZE}
          onNext={() => pagination.next(connection.pageInfo)}
          onPrevious={() => pagination.previous(connection.pageInfo)}
        />
      )}

      <ConfirmDialog
        open={deleting !== null}
        onOpenChange={(open) => !open && setDeleting(null)}
        title={`Delete “${deleting?.name ?? ""}”?`}
        description="Campaigns already created from this template keep their content."
        onConfirm={async () => {
          if (deleting) await remove.mutateAsync({ id: deleting.id })
        }}
      />
    </PageBody>
  )
}

