"use client"

import * as React from "react"
import { LogOutIcon, MonitorIcon } from "lucide-react"

import { ConfirmDialog } from "@/components/confirm-dialog"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Skeleton } from "@/components/ui/skeleton"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { formatDateTime, formatRelative } from "@/lib/format"
import { useSdkMutation, useSdkQuery } from "@/lib/graphql/hooks"

function describeAgent(ua: string | null): string {
  if (!ua) return "Unknown device"
  const browser = /Edg\//.test(ua)
    ? "Edge"
    : /Chrome\//.test(ua)
      ? "Chrome"
      : /Firefox\//.test(ua)
        ? "Firefox"
        : /Safari\//.test(ua)
          ? "Safari"
          : "Browser"
  const os = /Mac OS X/.test(ua)
    ? "macOS"
    : /Windows/.test(ua)
      ? "Windows"
      : /Android/.test(ua)
        ? "Android"
        : /iPhone|iPad/.test(ua)
          ? "iOS"
          : /Linux/.test(ua)
            ? "Linux"
            : ""
  return os ? `${browser} on ${os}` : browser
}

export function SessionsCard() {
  const { data, isPending } = useSdkQuery("AccountSessions", { first: 50 })
  const revoke = useSdkMutation("AccountRevokeSession", {
    invalidate: ["AccountSessions"],
    successMessage: "Session revoked",
  })
  const revokeOthers = useSdkMutation("AccountRevokeOtherSessions", {
    invalidate: ["AccountSessions"],
    successMessage: (d) => `Signed out ${d.revokeOtherSessions} other session(s)`,
  })
  const sessions = data?.sessions.nodes ?? []
  const others = sessions.filter((s) => !s.current).length

  return (
    <Card>
      <CardHeader>
        <CardTitle>Active sessions</CardTitle>
        <CardDescription>Devices currently signed in to your account.</CardDescription>
        <CardAction>
          <ConfirmDialog
            trigger={
              <Button variant="outline" size="sm" disabled={others === 0}>
                <LogOutIcon data-icon="inline-start" />
                Sign out others
              </Button>
            }
            title="Sign out all other sessions?"
            description="Every device except this one will need to sign in again."
            confirmLabel="Sign out others"
            onConfirm={() => revokeOthers.mutateAsync(undefined)}
          />
        </CardAction>
      </CardHeader>
      <CardContent>
        <div className="overflow-hidden rounded-lg border">
          <Table>
            <TableHeader className="bg-muted/50">
              <TableRow>
                <TableHead>Device</TableHead>
                <TableHead className="hidden md:table-cell">IP address</TableHead>
                <TableHead>Last active</TableHead>
                <TableHead className="hidden md:table-cell">Expires</TableHead>
                <TableHead className="w-0" />
              </TableRow>
            </TableHeader>
            <TableBody>
              {isPending
                ? Array.from({ length: 3 }).map((_, i) => (
                    <TableRow key={i}>
                      <TableCell colSpan={5}>
                        <Skeleton className="h-5 w-full" />
                      </TableCell>
                    </TableRow>
                  ))
                : sessions.map((s) => (
                    <TableRow key={s.id}>
                      <TableCell>
                        <div className="flex items-center gap-2">
                          <MonitorIcon className="text-muted-foreground" />
                          <span className="truncate">{describeAgent(s.userAgent)}</span>
                          {s.current && <Badge variant="secondary">This device</Badge>}
                        </div>
                      </TableCell>
                      <TableCell className="hidden font-mono text-muted-foreground md:table-cell">
                        {s.ip ?? "—"}
                      </TableCell>
                      <TableCell title={formatDateTime(s.lastSeenAt)}>{formatRelative(s.lastSeenAt)}</TableCell>
                      <TableCell className="hidden text-muted-foreground md:table-cell">
                        {formatDateTime(s.expiresAt)}
                      </TableCell>
                      <TableCell>
                        {!s.current && (
                          <ConfirmDialog
                            trigger={
                              <Button variant="ghost" size="sm">
                                Revoke
                              </Button>
                            }
                            title="Revoke this session?"
                            description="That device will be signed out immediately."
                            confirmLabel="Revoke"
                            onConfirm={() => revoke.mutateAsync({ id: s.id })}
                          />
                        )}
                      </TableCell>
                    </TableRow>
                  ))}
            </TableBody>
          </Table>
        </div>
      </CardContent>
    </Card>
  )
}
