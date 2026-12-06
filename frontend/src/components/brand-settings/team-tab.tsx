"use client"

import Link from "next/link"
import { ShieldCheckIcon, UsersIcon } from "lucide-react"

import { summarizeScopes, type Scope } from "@/components/access/scopes"
import { CursorPagination, useCursorPagination } from "@/components/data-table/cursor-pagination"
import { useAccess } from "@/components/shell/me-context"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle } from "@/components/ui/empty"
import { Skeleton } from "@/components/ui/skeleton"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import type { BrandSettingsFieldsFragment } from "@/gql/sdk"
import { useSdkQuery } from "@/lib/graphql/hooks"

const PAGE_SIZE = 20

/** Who can open this brand. Members and permissions are managed account-wide. */
export function TeamTab({ brand }: { brand: BrandSettingsFieldsFragment }) {
  const access = useAccess()
  const pagination = useCursorPagination(PAGE_SIZE)
  const { data, isPending } = useSdkQuery("BrandTeam", { id: brand.id, ...pagination.variables })
  const connection = data?.brand?.team
  const members = connection?.nodes ?? []

  return (
    <Card>
      <CardHeader>
        <CardTitle>Team access</CardTitle>
        <CardDescription>Team members who can open {brand.name}. Their permissions are managed in Account → Team.</CardDescription>
        {access.team && (
          <CardAction>
            <Button variant="outline" render={<Link href="/account?tab=team" />} nativeButton={false}>
              <UsersIcon data-icon="inline-start" />
              Manage team
            </Button>
          </CardAction>
        )}
      </CardHeader>
      <CardContent className="flex flex-col gap-4">
        {isPending ? (
          <Skeleton className="h-24 w-full" />
        ) : members.length === 0 ? (
          <Empty className="border">
            <EmptyHeader>
              <EmptyMedia variant="icon">
                <UsersIcon />
              </EmptyMedia>
              <EmptyTitle>Only you</EmptyTitle>
              <EmptyDescription>No team member has access to this brand yet.</EmptyDescription>
            </EmptyHeader>
          </Empty>
        ) : (
          <div className="overflow-x-auto rounded-lg border">
            <Table>
              <TableHeader className="bg-muted/50">
                <TableRow>
                  <TableHead>Member</TableHead>
                  <TableHead>Permissions</TableHead>
                  <TableHead>2FA</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {members.map((m) => (
                  <TableRow key={m.id}>
                    <TableCell>
                      <div className="flex flex-col">
                        <span className="font-medium">{m.name || m.email}</span>
                        {m.name && <span className="text-xs text-muted-foreground">{m.email}</span>}
                      </div>
                    </TableCell>
                    <TableCell className="max-w-80">
                      <span className="line-clamp-2">{summarizeScopes(m.scopes as Scope[])}</span>
                    </TableCell>
                    <TableCell>
                      {m.twoFactorEnabled ? (
                        <Badge variant="secondary">
                          <ShieldCheckIcon />
                          On
                        </Badge>
                      ) : (
                        <Badge variant="outline">Off</Badge>
                      )}
                    </TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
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
      </CardContent>
    </Card>
  )
}
