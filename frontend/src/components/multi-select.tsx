"use client"

import * as React from "react"

import {
  Combobox,
  ComboboxChip,
  ComboboxChips,
  ComboboxChipsInput,
  ComboboxContent,
  ComboboxEmpty,
  ComboboxItem,
  ComboboxList,
  ComboboxValue,
  useComboboxAnchor,
} from "@/components/ui/combobox"
import { Item, ItemContent, ItemDescription, ItemTitle } from "@/components/ui/item"

export interface MultiSelectOption {
  value: string
  label: string
  hint?: string
}

/** Multi-select with chips over Base UI Combobox; value is a list of ids. */
export function MultiSelect({
  id,
  options,
  value,
  onChange,
  placeholder,
  emptyText = "Nothing found.",
  disabled,
}: {
  id?: string
  options: MultiSelectOption[]
  value: string[]
  onChange: (value: string[]) => void
  placeholder?: string
  emptyText?: string
  disabled?: boolean
}) {
  const anchor = useComboboxAnchor()
  const selected = React.useMemo(
    () => options.filter((o) => value.includes(o.value)),
    [options, value]
  )
  return (
    <Combobox
      multiple
      autoHighlight
      items={options}
      value={selected}
      disabled={disabled}
      onValueChange={(next: MultiSelectOption[]) => onChange(next.map((o) => o.value))}
      itemToStringLabel={(o: MultiSelectOption) => o.label}
      itemToStringValue={(o: MultiSelectOption) => o.value}
      isItemEqualToValue={(a: MultiSelectOption, b: MultiSelectOption) => a.value === b.value}
    >
      <ComboboxChips ref={anchor} className="w-full">
        <ComboboxValue>
          {(values: MultiSelectOption[]) => (
            <React.Fragment>
              {values.map((o) => (
                <ComboboxChip key={o.value}>{o.label}</ComboboxChip>
              ))}
              <ComboboxChipsInput id={id} placeholder={values.length ? undefined : placeholder} />
            </React.Fragment>
          )}
        </ComboboxValue>
      </ComboboxChips>
      <ComboboxContent anchor={anchor}>
        <ComboboxEmpty>{emptyText}</ComboboxEmpty>
        <ComboboxList>
          {(o: MultiSelectOption) => (
            <ComboboxItem key={o.value} value={o}>
              <Item size="xs" className="p-0">
                <ItemContent>
                  <ItemTitle className="whitespace-nowrap">{o.label}</ItemTitle>
                  {o.hint && <ItemDescription>{o.hint}</ItemDescription>}
                </ItemContent>
              </Item>
            </ComboboxItem>
          )}
        </ComboboxList>
      </ComboboxContent>
    </Combobox>
  )
}
