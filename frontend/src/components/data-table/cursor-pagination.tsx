"use client"

import * as React from "react"
import { ChevronLeftIcon, ChevronRightIcon } from "lucide-react"

import { Button } from "@/components/ui/button"
import { formatNumber } from "@/lib/format"

export interface PageInfoLike {
  hasNextPage: boolean
  hasPreviousPage: boolean
  startCursor?: string | null
  endCursor?: string | null
}

export interface CursorState {
  first?: number
  after?: string
  last?: number
  before?: string
}

/** Cursor pagination state for Relay connections (`first/after`, `last/before`). */
export function useCursorPagination(pageSize = 25) {
  const [state, setState] = React.useState<CursorState>({ first: pageSize })
  const [page, setPage] = React.useState(1)
  return {
    variables: state,
    page,
    pageSize,
    reset: React.useCallback(() => {
      setState({ first: pageSize })
      setPage(1)
    }, [pageSize]),
    next: (pageInfo: PageInfoLike) => {
      if (!pageInfo.endCursor) return
      setState({ first: pageSize, after: pageInfo.endCursor })
      setPage((p) => p + 1)
    },
    previous: (pageInfo: PageInfoLike) => {
      if (!pageInfo.startCursor) return
      setState({ last: pageSize, before: pageInfo.startCursor })
      setPage((p) => Math.max(1, p - 1))
    },
  }
}

export function CursorPagination({
  pageInfo,
  totalCount,
  page,
  pageSize,
  onNext,
  onPrevious,
  children,
}: {
  pageInfo?: PageInfoLike
  totalCount?: number
  page: number
  pageSize: number
  onNext: () => void
  onPrevious: () => void
  children?: React.ReactNode
}) {
  const totalPages = totalCount ? Math.max(1, Math.ceil(totalCount / pageSize)) : undefined
  return (
    <div className="flex flex-wrap items-center justify-between gap-3 text-sm">
      <div className="text-muted-foreground">
        {children ?? (totalCount !== undefined ? `${formatNumber(totalCount)} total` : null)}
      </div>
      <div className="flex items-center gap-2">
        <span className="text-muted-foreground tabular-nums">
          Page {page}
          {totalPages ? ` of ${totalPages}` : ""}
        </span>
        <Button
          variant="outline"
          size="icon-sm"
          onClick={onPrevious}
          disabled={!pageInfo?.hasPreviousPage && page <= 1}
          aria-label="Previous page"
        >
          <ChevronLeftIcon />
        </Button>
        <Button
          variant="outline"
          size="icon-sm"
          onClick={onNext}
          disabled={!pageInfo?.hasNextPage}
          aria-label="Next page"
        >
          <ChevronRightIcon />
        </Button>
      </div>
    </div>
  )
}
