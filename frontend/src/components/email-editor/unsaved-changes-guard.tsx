"use client"

import { useNavigationBlocker } from "@/components/shell/navigation-guard"

/**
 * Blocks leaving the page while `dirty` (links, programmatic navigation,
 * Back/Forward, reload). `flush` is tried first, so a pending save can land
 * before the user is asked anything.
 */
export function UnsavedChangesGuard({ dirty, flush }: { dirty: boolean; flush?: () => Promise<void> }) {
  useNavigationBlocker({ dirty, flush })
  return null
}
