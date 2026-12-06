"use client"

import * as React from "react"
import { ArrowRightIcon, UsersIcon } from "lucide-react"

import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardAction, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "@/components/ui/card"
import {
  Field,
  FieldDescription,
  FieldGroup,
  FieldLabel,
  FieldLegend,
  FieldSeparator,
  FieldSet,
} from "@/components/ui/field"
import { Skeleton } from "@/components/ui/skeleton"
import { Spinner } from "@/components/ui/spinner"
import { formatNumber, formatCount } from "@/lib/format"
import { useSdkMutation, useSdkQuery } from "@/lib/graphql/hooks"
import { MultiSelect, type MultiSelectOption } from "@/components/multi-select"
import { audienceFromCampaign, type Audience, type EditableCampaign } from "./types"
import { useDebouncedValue } from "./use-debounced"

export function AudienceStep({
  campaign,
  brandId,
  onNext,
}: {
  campaign: EditableCampaign
  brandId: string
  onNext: () => void
}) {
  const [audience, setAudience] = React.useState<Audience>(() => audienceFromCampaign(campaign))
  const options = useSdkQuery("CampaignAudienceOptions", { brandId })
  const debouncedAudience = useDebouncedValue(audience, 400)
  const size = useSdkQuery(
    "CampaignAudienceSize",
    { brandId, audience: debouncedAudience },
    { enabled: debouncedAudience.listIds.length + debouncedAudience.segmentIds.length > 0, placeholderData: (p) => p }
  )
  const save = useSdkMutation("CampaignUpdateAudience", {
    invalidate: ["CampaignEdit"],
    successMessage: "Audience saved",
  })

  const listOptions: MultiSelectOption[] = React.useMemo(
    () =>
      (options.data?.brand?.lists.nodes ?? []).map((l) => ({
        value: l.id,
        label: l.name,
        hint: `${formatNumber(l.counts.active)} active`,
      })),
    [options.data]
  )
  const segmentOptions: MultiSelectOption[] = React.useMemo(
    () =>
      (options.data?.brand?.segments.nodes ?? []).map((s) => ({
        value: s.id,
        label: s.name,
        hint: `${s.list.name} · ${formatNumber(s.subscriberCount)} matching`,
      })),
    [options.data]
  )

  const set = (key: keyof Audience) => (value: string[]) => setAudience((a) => ({ ...a, [key]: value }))
  const hasTargets = audience.listIds.length + audience.segmentIds.length > 0

  async function persist(next: boolean) {
    await save.mutateAsync({ id: campaign.id, audience })
    if (next) onNext()
  }

  const field = (
    key: keyof Audience,
    label: string,
    description: string,
    opts: MultiSelectOption[],
    placeholder: string
  ) => (
    <Field>
      <FieldLabel htmlFor={`audience-${key}`}>{label}</FieldLabel>
      <MultiSelect
        id={`audience-${key}`}
        options={opts}
        value={audience[key]}
        onChange={set(key)}
        placeholder={placeholder}
      />
      <FieldDescription>{description}</FieldDescription>
    </Field>
  )

  return (
    <div className="mx-auto flex w-full max-w-3xl flex-col gap-6 p-4 md:p-6 lg:p-8">
      <Card>
        <CardHeader>
          <CardTitle>Audience</CardTitle>
          <CardDescription>Choose who receives this campaign. Duplicates are sent only once.</CardDescription>
          <CardAction>
            <Badge variant={hasTargets ? "secondary" : "outline"} className="tabular-nums">
              {size.isFetching ? <Spinner /> : <UsersIcon />}
              {hasTargets ? `${formatCount(size.data?.audienceSize ?? 0, "recipient", "recipients")}` : "No recipients"}
            </Badge>
          </CardAction>
        </CardHeader>
        <CardContent>
          {options.isPending ? (
            <div className="flex flex-col gap-4">
              <Skeleton className="h-16" />
              <Skeleton className="h-16" />
            </div>
          ) : (
            <FieldGroup>
              <FieldSet>
                <FieldLegend variant="label">Send to</FieldLegend>
                <FieldGroup>
                  {field("listIds", "Lists", "Everyone active on these lists.", listOptions, "Choose lists…")}
                  {field(
                    "segmentIds",
                    "Segments",
                    "Subscribers matching these segments.",
                    segmentOptions,
                    "Choose segments…"
                  )}
                </FieldGroup>
              </FieldSet>
              <FieldSeparator />
              <FieldSet>
                <FieldLegend variant="label">Exclude</FieldLegend>
                <FieldGroup>
                  {field(
                    "excludedListIds",
                    "Lists",
                    "Skip anyone who is on these lists.",
                    listOptions,
                    "Exclude lists…"
                  )}
                  {field(
                    "excludedSegmentIds",
                    "Segments",
                    "Skip anyone matching these segments.",
                    segmentOptions,
                    "Exclude segments…"
                  )}
                </FieldGroup>
              </FieldSet>
            </FieldGroup>
          )}
        </CardContent>
        <CardFooter className="justify-end gap-2">
          <Button variant="outline" disabled={save.isPending} onClick={() => persist(false)}>
            Save
          </Button>
          <Button disabled={save.isPending || !hasTargets} onClick={() => persist(true)}>
            {save.isPending && <Spinner data-icon="inline-start" />}
            Save and review
            <ArrowRightIcon data-icon="inline-end" />
          </Button>
        </CardFooter>
      </Card>
    </div>
  )
}
