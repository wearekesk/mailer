"use client"

import { WrenchIcon } from "lucide-react"

import { ConfirmDialog } from "@/components/confirm-dialog"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Item, ItemActions, ItemContent, ItemDescription, ItemMedia, ItemTitle } from "@/components/ui/item"
import { useSdkMutation } from "@/lib/graphql/hooks"

export function MaintenanceCard() {
  const reset = useSdkMutation("AccountResetSchedulerLock", { successMessage: "Scheduler lock released" })
  return (
    <Card>
      <CardHeader>
        <CardTitle>Maintenance</CardTitle>
        <CardDescription>Recovery tools for the background scheduler.</CardDescription>
      </CardHeader>
      <CardContent>
        <Item variant="outline">
          <ItemMedia variant="icon">
            <WrenchIcon />
          </ItemMedia>
          <ItemContent>
            <ItemTitle>Reset scheduler lock</ItemTitle>
            <ItemDescription>
              Use only if scheduled campaigns are stuck after a crash or restart.
            </ItemDescription>
          </ItemContent>
          <ItemActions>
            <ConfirmDialog
              trigger={
                <Button variant="outline" size="sm">
                  Reset lock
                </Button>
              }
              title="Reset the scheduler lock?"
              description="If a send is genuinely still running, resetting the lock can cause duplicate sends."
              confirmLabel="Reset lock"
              onConfirm={() => reset.mutateAsync(undefined)}
            />
          </ItemActions>
        </Item>
      </CardContent>
    </Card>
  )
}
