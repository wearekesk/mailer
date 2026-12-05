"use client"

import * as React from "react"
import { useQueryClient } from "@tanstack/react-query"
import { OctagonXIcon, RadioIcon } from "lucide-react"

import { ConfirmDialog } from "@/components/confirm-dialog"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Progress, ProgressLabel, ProgressValue } from "@/components/ui/progress"
import type { SchemaCampaignStatus } from "@/gql/sdk"
import { formatNumber } from "@/lib/format"
import { useSdkMutation } from "@/lib/graphql/hooks"
import { sdk } from "@/lib/graphql/sdk"
import { subscribeCampaignProgress } from "@/lib/graphql/ws"

interface Snapshot {
  status: SchemaCampaignStatus
  recipients: number
  toSend: number
  errors: number
}

/**
 * Live send progress: GraphQL subscription over /graphql/ws, falling back to
 * polling every 5s when the socket is unavailable.
 */
export function ProgressCard({
  campaignId,
  initial,
}: {
  campaignId: string
  initial: Snapshot
}) {
  const queryClient = useQueryClient()
  const [snapshot, setSnapshot] = React.useState<Snapshot>(initial)
  const [live, setLive] = React.useState(false)
  const stop = useSdkMutation("CampaignStop", {
    invalidate: ["CampaignReport", "CampaignList"],
    successMessage: "Campaign stopped",
  })

  React.useEffect(() => {
    let pollId: ReturnType<typeof setInterval> | null = null
    let cancelled = false

    const finished = (status: SchemaCampaignStatus) => status === "SENT" || status === "STOPPED"
    const onUpdate = (next: Snapshot) => {
      if (cancelled) return
      setSnapshot(next)
      if (finished(next.status)) {
        void queryClient.invalidateQueries({
          predicate: (q) => q.queryKey[0] === "CampaignReport" || q.queryKey[0] === "CampaignList",
        })
      }
    }

    const startPolling = () => {
      if (pollId) return
      setLive(false)
      pollId = setInterval(async () => {
        try {
          const res = await sdk().CampaignStatusPoll({ id: campaignId })
          const c = res.campaign
          if (!c) return
          onUpdate({ status: c.status, recipients: c.recipients, toSend: c.toSend, errors: 0 })
          if (finished(c.status) && pollId) clearInterval(pollId)
        } catch {
          // Keep polling; transient errors are fine.
        }
      }, 5000)
    }

    const unsubscribe = subscribeCampaignProgress(
      { id: campaignId },
      {
        next: (p) => {
          setLive(true)
          onUpdate({ status: p.status, recipients: p.recipients, toSend: p.toSend, errors: p.errors })
        },
        error: startPolling,
        complete: () => setLive(false),
      }
    )

    return () => {
      cancelled = true
      unsubscribe()
      if (pollId) clearInterval(pollId)
    }
  }, [campaignId, queryClient])

  const pct = snapshot.toSend > 0 ? Math.min(100, Math.round((snapshot.recipients / snapshot.toSend) * 100)) : 0

  return (
    <Card>
      <CardHeader>
        <CardTitle>Sending in progress</CardTitle>
        <CardDescription>
          {formatNumber(snapshot.recipients)} of {formatNumber(snapshot.toSend)} delivered
          {snapshot.errors > 0 && ` · ${formatNumber(snapshot.errors)} errors`}
        </CardDescription>
        <CardAction className="flex items-center gap-2">
          <Badge variant={live ? "secondary" : "outline"}>
            <RadioIcon />
            {live ? "Live" : "Refreshing every 5s"}
          </Badge>
          {snapshot.status === "SENDING" && (
            <ConfirmDialog
              trigger={
                <Button variant="destructive" size="sm">
                  <OctagonXIcon data-icon="inline-start" />
                  Stop
                </Button>
              }
              title="Stop sending?"
              description="Subscribers who already received the email keep it. The rest won't get it."
              confirmLabel="Stop campaign"
              onConfirm={() => stop.mutateAsync({ id: campaignId })}
            />
          )}
        </CardAction>
      </CardHeader>
      <CardContent>
        <Progress value={pct}>
          <ProgressLabel>{snapshot.status === "SENDING" ? "Delivering" : "Finished"}</ProgressLabel>
          <ProgressValue />
        </Progress>
      </CardContent>
    </Card>
  )
}
