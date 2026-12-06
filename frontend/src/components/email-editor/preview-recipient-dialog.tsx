"use client"

import * as React from "react"
import { SparklesIcon, UserIcon } from "lucide-react"

import {
  Command,
  CommandEmpty,
  CommandGroup,
  CommandInput,
  CommandItem,
  CommandList,
} from "@/components/ui/command"
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from "@/components/ui/dialog"
import { Spinner } from "@/components/ui/spinner"
import { useSdkQuery } from "@/lib/graphql/hooks"

export interface PreviewRecipient {
  id: string
  email: string
  name?: string | null
}

function useDebounced<T>(value: T, delay = 250) {
  const [debounced, setDebounced] = React.useState(value)
  React.useEffect(() => {
    const id = setTimeout(() => setDebounced(value), delay)
    return () => clearTimeout(id)
  }, [value, delay])
  return debounced
}

/**
 * "Preview as…" picker opened from Templatical's `resolvePreview` in preview
 * mode. Picking `null` previews with sample values; dismissing keeps the
 * current choice.
 */
export function PreviewRecipientDialog({
  open,
  listId,
  current,
  onPick,
  onDismiss,
}: {
  open: boolean
  listId: string
  current: PreviewRecipient | null
  onPick: (recipient: PreviewRecipient | null) => void
  onDismiss: () => void
}) {
  const [search, setSearch] = React.useState("")
  const debounced = useDebounced(search.trim())
  const { data, isFetching } = useSdkQuery(
    "PreviewSubscriberSearch",
    { listId, search: debounced || undefined, first: 20 },
    { enabled: open, placeholderData: (prev) => prev }
  )
  const subscribers = data?.list?.subscribers.nodes ?? []

  return (
    <Dialog open={open} onOpenChange={(next) => !next && onDismiss()}>
      <DialogContent className="overflow-hidden p-0 sm:max-w-md">
        <DialogHeader className="px-4 pt-4">
          <DialogTitle>Preview as…</DialogTitle>
          <DialogDescription>
            Pick a subscriber to render their personalization, or use sample values.
          </DialogDescription>
        </DialogHeader>
        <Command shouldFilter={false}>
          <CommandInput placeholder="Search subscribers by email or name…" value={search} onValueChange={setSearch} />
          <CommandList>
            <CommandEmpty>{isFetching ? <Spinner className="mx-auto" /> : "No subscribers found."}</CommandEmpty>
            <CommandGroup heading="Data">
              <CommandItem value="__sample" onSelect={() => onPick(null)}>
                <SparklesIcon />
                Sample values
                {!current && <span className="ml-auto text-xs text-muted-foreground">Current</span>}
              </CommandItem>
            </CommandGroup>
            {subscribers.length > 0 && (
              <CommandGroup heading="Subscribers">
                {subscribers.map((s) => (
                  <CommandItem
                    key={s.id}
                    value={s.id}
                    onSelect={() => onPick({ id: s.id, email: s.email, name: s.name })}
                  >
                    <UserIcon />
                    <span className="truncate">{s.name ? `${s.name} · ${s.email}` : s.email}</span>
                    {current?.id === s.id && <span className="ml-auto text-xs text-muted-foreground">Current</span>}
                  </CommandItem>
                ))}
              </CommandGroup>
            )}
          </CommandList>
        </Command>
      </DialogContent>
    </Dialog>
  )
}
