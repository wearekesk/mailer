import * as React from "react"
import { TrendingDownIcon, TrendingUpIcon } from "lucide-react"

import { Badge } from "@/components/ui/badge"
import {
  Card,
  CardAction,
  CardDescription,
  CardFooter,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"
import { Skeleton } from "@/components/ui/skeleton"

/** KPI tile (adapted from the dashboard-01 section cards). */
export function KpiCard({
  label,
  value,
  delta,
  deltaLabel,
  footer,
  hint,
  loading,
}: {
  label: string
  value: React.ReactNode
  /** Signed change shown as a badge, e.g. "+12.5%". Positive renders trending up. */
  delta?: { value: string; positive: boolean }
  deltaLabel?: string
  footer?: React.ReactNode
  hint?: React.ReactNode
  loading?: boolean
}) {
  return (
    <Card className="@container/card">
      <CardHeader>
        <CardDescription>{label}</CardDescription>
        <CardTitle className="text-2xl font-semibold tabular-nums @[250px]/card:text-3xl">
          {loading ? <Skeleton className="h-8 w-24" /> : value}
        </CardTitle>
        {delta && !loading && (
          <CardAction>
            <Badge variant="outline">
              {delta.positive ? <TrendingUpIcon /> : <TrendingDownIcon />}
              {delta.value}
            </Badge>
          </CardAction>
        )}
      </CardHeader>
      {(footer || hint || deltaLabel) && (
        <CardFooter className="flex-col items-start gap-1 text-sm">
          {footer && <div className="line-clamp-1 flex gap-2 font-medium">{footer}</div>}
          {(hint || deltaLabel) && <div className="text-muted-foreground">{hint ?? deltaLabel}</div>}
        </CardFooter>
      )}
    </Card>
  )
}

/** Responsive grid for KPI cards. */
export function KpiGrid({ children }: { children: React.ReactNode }) {
  return (
    <div className="grid grid-cols-1 gap-4 *:data-[slot=card]:bg-linear-to-t *:data-[slot=card]:from-primary/5 *:data-[slot=card]:to-card *:data-[slot=card]:shadow-xs @xl/main:grid-cols-2 @5xl/main:grid-cols-4 dark:*:data-[slot=card]:bg-card">
      {children}
    </div>
  )
}
