import type { CampaignEditQuery } from "@/gql/sdk"

export type EditableCampaign = NonNullable<CampaignEditQuery["campaign"]>

export function audienceFromCampaign(c: EditableCampaign) {
  return {
    listIds: c.audience.lists.nodes.map((n) => n.id),
    excludedListIds: c.audience.excludedLists.nodes.map((n) => n.id),
    segmentIds: c.audience.segments.nodes.map((n) => n.id),
    excludedSegmentIds: c.audience.excludedSegments.nodes.map((n) => n.id),
  }
}

export type Audience = ReturnType<typeof audienceFromCampaign>
