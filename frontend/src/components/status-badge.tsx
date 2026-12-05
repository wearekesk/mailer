import {
  BanIcon,
  CircleCheckIcon,
  CircleDashedIcon,
  ClockIcon,
  LoaderIcon,
  MailWarningIcon,
  OctagonXIcon,
  PauseCircleIcon,
  PencilLineIcon,
  ShieldAlertIcon,
} from "lucide-react"

import { Badge } from "@/components/ui/badge"
import type {
  SchemaCampaignStatus as CampaignStatus,
  SchemaImportStatus as ImportStatus,
  SchemaSubscriberStatus as SubscriberStatus,
} from "@/gql/sdk"

export function CampaignStatusBadge({ status }: { status: CampaignStatus }) {
  switch (status) {
    case "DRAFT":
      return (
        <Badge variant="outline">
          <PencilLineIcon />
          Draft
        </Badge>
      )
    case "SCHEDULED":
      return (
        <Badge variant="secondary">
          <ClockIcon />
          Scheduled
        </Badge>
      )
    case "SENDING":
      return (
        <Badge>
          <LoaderIcon className="animate-spin" />
          Sending
        </Badge>
      )
    case "SENT":
      return (
        <Badge variant="secondary">
          <CircleCheckIcon />
          Sent
        </Badge>
      )
    case "STOPPED":
      return (
        <Badge variant="destructive">
          <PauseCircleIcon />
          Stopped
        </Badge>
      )
  }
}

export function SubscriberStatusBadge({ status }: { status: SubscriberStatus }) {
  switch (status) {
    case "SUBSCRIBED":
      return (
        <Badge variant="secondary">
          <CircleCheckIcon />
          Subscribed
        </Badge>
      )
    case "UNCONFIRMED":
      return (
        <Badge variant="outline">
          <CircleDashedIcon />
          Unconfirmed
        </Badge>
      )
    case "UNSUBSCRIBED":
      return (
        <Badge variant="outline">
          <BanIcon />
          Unsubscribed
        </Badge>
      )
    case "BOUNCED":
      return (
        <Badge variant="destructive">
          <OctagonXIcon />
          Bounced
        </Badge>
      )
    case "SOFT_BOUNCED":
      return (
        <Badge variant="outline">
          <MailWarningIcon />
          Soft bounce
        </Badge>
      )
    case "COMPLAINED":
      return (
        <Badge variant="destructive">
          <ShieldAlertIcon />
          Complained
        </Badge>
      )
  }
}

export function ImportStatusBadge({ status }: { status: ImportStatus }) {
  const map: Record<ImportStatus, { label: string; variant: "default" | "secondary" | "outline" | "destructive" }> = {
    QUEUED: { label: "Queued", variant: "outline" },
    RUNNING: { label: "Importing", variant: "default" },
    COMPLETED: { label: "Completed", variant: "secondary" },
    FAILED: { label: "Failed", variant: "destructive" },
    CANCELLED: { label: "Cancelled", variant: "outline" },
  }
  const { label, variant } = map[status]
  return <Badge variant={variant}>{label}</Badge>
}
