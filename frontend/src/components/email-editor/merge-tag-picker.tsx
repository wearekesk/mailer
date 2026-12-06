"use client"

import * as React from "react"
import { BracesIcon } from "lucide-react"

import {
  Command,
  CommandEmpty,
  CommandGroup,
  CommandInput,
  CommandItem,
  CommandList,
} from "@/components/ui/command"
import {
  InputGroup,
  InputGroupAddon,
  InputGroupButton,
  InputGroupInput,
  InputGroupTextarea,
} from "@/components/ui/input-group"
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover"
import { useSdkQuery } from "@/lib/graphql/hooks"
import type { Personalization } from "./merge-tags"

export interface MergeTagOption {
  label: string
  value: string
  group?: string
  description?: string
}

/**
 * Personalization defined by the backend: `List.personalization` (built-ins
 * + the list's custom fields and segments) when a list is known, otherwise
 * `Brand.personalization`.
 */
export function usePersonalization(brandId: string, listId?: string | null): Personalization | undefined {
  const list = useSdkQuery("ListPersonalization", { listId: listId ?? "" }, { enabled: !!listId, staleTime: 300_000 })
  const brand = useSdkQuery("BrandPersonalization", { brandId }, { enabled: !listId, staleTime: 300_000 })
  return listId ? list.data?.list?.personalization : brand.data?.brand?.personalization
}

/** Merge tags for the picker, from the backend (Liquid values). */
export function useMergeTagOptions(brandId: string, listId?: string | null): MergeTagOption[] {
  const p = usePersonalization(brandId, listId)
  return React.useMemo(
    () =>
      (p?.mergeTags ?? []).map((t) => ({
        label: t.label,
        value: t.value,
        group: t.group ?? undefined,
        description: t.description ?? undefined,
      })),
    [p]
  )
}

type TextControl = HTMLInputElement | HTMLTextAreaElement

/** Insert `token` at the control's caret (replacing any selection). */
function insertAtCaret(el: TextControl | null, current: string, token: string, onChange: (value: string) => void) {
  const start = el?.selectionStart ?? current.length
  const end = el?.selectionEnd ?? current.length
  const next = current.slice(0, start) + token + current.slice(end)
  onChange(next)
  const caret = start + token.length
  requestAnimationFrame(() => {
    if (!el) return
    el.focus()
    el.setSelectionRange(caret, caret)
  })
}

/** Searchable, grouped personalization tag menu (Popover + Command). */
export function MergeTagPicker({
  tags,
  onSelect,
}: {
  tags: MergeTagOption[]
  onSelect: (token: string) => void
}) {
  const [open, setOpen] = React.useState(false)
  const groups = React.useMemo(() => {
    const map = new Map<string, MergeTagOption[]>()
    for (const tag of tags) {
      const key = tag.group ?? "Tags"
      map.set(key, [...(map.get(key) ?? []), tag])
    }
    return Array.from(map.entries())
  }, [tags])

  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger render={<InputGroupButton size="xs" aria-label="Insert personalization tag" />}>
        <BracesIcon />
        Personalize
      </PopoverTrigger>
      <PopoverContent className="w-72 p-0" align="end">
        <Command>
          <CommandInput placeholder="Search tags…" />
          <CommandList>
            <CommandEmpty>{tags.length ? "No tags found." : "Loading tags…"}</CommandEmpty>
            {groups.map(([group, items]) => (
              <CommandGroup key={group} heading={group}>
                {items.map((tag) => (
                  <CommandItem
                    key={tag.value}
                    value={`${tag.label} ${tag.value}`}
                    onSelect={() => {
                      setOpen(false)
                      onSelect(tag.value)
                    }}
                  >
                    <span className="truncate">{tag.label}</span>
                    <span className="ml-auto truncate font-mono text-xs text-muted-foreground">{tag.value}</span>
                  </CommandItem>
                ))}
              </CommandGroup>
            ))}
          </CommandList>
        </Command>
      </PopoverContent>
    </Popover>
  )
}

type InputProps = Omit<React.ComponentProps<typeof InputGroupInput>, "value" | "onChange"> & {
  value: string
  onValueChange: (value: string) => void
  tags: MergeTagOption[]
}

/** Text input with a personalization tag picker inserting at the caret. */
export const MergeTagInput = React.forwardRef<HTMLInputElement, InputProps>(function MergeTagInput(
  { value, onValueChange, tags, ...props },
  ref
) {
  const inner = React.useRef<HTMLInputElement | null>(null)
  React.useImperativeHandle(ref, () => inner.current as HTMLInputElement)
  return (
    <InputGroup>
      <InputGroupInput
        ref={inner}
        value={value}
        onChange={(event) => onValueChange(event.target.value)}
        {...props}
      />
      <InputGroupAddon align="inline-end">
        <MergeTagPicker tags={tags} onSelect={(token) => insertAtCaret(inner.current, value, token, onValueChange)} />
      </InputGroupAddon>
    </InputGroup>
  )
})

type TextareaProps = Omit<React.ComponentProps<typeof InputGroupTextarea>, "value" | "onChange"> & {
  value: string
  onValueChange: (value: string) => void
  tags: MergeTagOption[]
  /** Extra controls next to the picker (e.g. a regenerate button). */
  actions?: React.ReactNode
}

/** Textarea with a personalization tag picker inserting at the caret. */
export function MergeTagTextarea({ value, onValueChange, tags, actions, ...props }: TextareaProps) {
  const inner = React.useRef<HTMLTextAreaElement | null>(null)
  return (
    <InputGroup>
      <InputGroupTextarea
        ref={inner}
        value={value}
        onChange={(event) => onValueChange(event.target.value)}
        {...props}
      />
      <InputGroupAddon align="block-end" className="justify-between">
        {actions ?? <span />}
        <MergeTagPicker tags={tags} onSelect={(token) => insertAtCaret(inner.current, value, token, onValueChange)} />
      </InputGroupAddon>
    </InputGroup>
  )
}

/** Hint shown under subject fields. */
export const PERSONALIZE_HINT = "Insert personalization tags with the tag button."
