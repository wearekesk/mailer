"use client"

import { InfoIcon } from "lucide-react"

import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Item, ItemActions, ItemContent, ItemDescription, ItemGroup, ItemTitle } from "@/components/ui/item"
import { Popover, PopoverContent, PopoverDescription, PopoverHeader, PopoverTitle, PopoverTrigger } from "@/components/ui/popover"
import { Progress } from "@/components/ui/progress"
import { formatPercent } from "@/lib/format"

function verdict(score: number) {
  if (score >= 80) return { label: "Excellent", variant: "secondary" as const }
  if (score >= 60) return { label: "Good", variant: "secondary" as const }
  if (score >= 40) return { label: "Fair", variant: "outline" as const }
  return { label: "Needs work", variant: "destructive" as const }
}

/** 0–100 campaign health score with a breakdown of what moved it. */
export function ScoreCard({
  score,
  breakdown,
}: {
  score: number
  breakdown: { label: string; impact: number; value: number }[]
}) {
  const v = verdict(score)
  return (
    <Card className="@container/card">
      <CardHeader>
        <CardDescription>Campaign score</CardDescription>
        <CardTitle className="flex items-baseline gap-1 text-4xl font-semibold tabular-nums">
          {score}
          <span className="text-base font-normal text-muted-foreground">/ 100</span>
        </CardTitle>
        <CardAction className="flex items-center gap-1">
          <Badge variant={v.variant}>{v.label}</Badge>
          <Popover>
            <PopoverTrigger render={<Button variant="ghost" size="icon-sm" aria-label="How the score is calculated" />}>
              <InfoIcon />
            </PopoverTrigger>
            <PopoverContent align="end" className="w-80">
              <PopoverHeader>
                <PopoverTitle>What shaped the score</PopoverTitle>
                <PopoverDescription>Each factor adds or removes points from a baseline.</PopoverDescription>
              </PopoverHeader>
              <ItemGroup>
                {breakdown.map((f) => (
                  <Item key={f.label} size="sm" className="px-0">
                    <ItemContent>
                      <ItemTitle>{f.label}</ItemTitle>
                      <ItemDescription>{formatPercent(f.value)}</ItemDescription>
                    </ItemContent>
                    <ItemActions>
                      <Badge variant={f.impact < 0 ? "destructive" : "secondary"} className="tabular-nums">
                        {f.impact > 0 ? "+" : ""}
                        {f.impact.toFixed(1)}
                      </Badge>
                    </ItemActions>
                  </Item>
                ))}
              </ItemGroup>
            </PopoverContent>
          </Popover>
        </CardAction>
      </CardHeader>
      <CardContent>
        <Progress value={score} aria-label="Campaign score" />
      </CardContent>
    </Card>
  )
}
