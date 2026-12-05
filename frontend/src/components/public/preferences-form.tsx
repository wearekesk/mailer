"use client"

import * as React from "react"

import { Button } from "@/components/ui/button"
import { Checkbox } from "@/components/ui/checkbox"
import { Field, FieldDescription, FieldGroup, FieldLabel, FieldLegend, FieldSet } from "@/components/ui/field"
import { Spinner } from "@/components/ui/spinner"
import { toast } from "@/components/ui/toast"
import type { PublicPreferencesFieldsFragment } from "@/gql/sdk"
import { sdk } from "@/lib/graphql/sdk"
import { FormError } from "@/components/auth/form-error"

export function PreferencesForm({
  listToken,
  subscriberToken,
  initial,
}: {
  listToken: string
  subscriberToken: string
  initial: PublicPreferencesFieldsFragment
}) {
  const [prefs, setPrefs] = React.useState(initial)
  const [selected, setSelected] = React.useState<Set<string>>(
    () => new Set(initial.lists.filter((l) => l.subscribed).map((l) => l.listToken))
  )
  const [pending, setPending] = React.useState(false)
  const [error, setError] = React.useState<unknown>(null)

  function toggle(token: string, checked: boolean) {
    setSelected((prev) => {
      const next = new Set(prev)
      if (checked) next.add(token)
      else next.delete(token)
      return next
    })
  }

  async function save(lists: string[]) {
    setPending(true)
    setError(null)
    try {
      const { savePreferences } = await sdk().PublicSavePreferences({
        listToken,
        subscriberToken,
        subscribedLists: lists,
      })
      setPrefs(savePreferences)
      setSelected(new Set(savePreferences.lists.filter((l) => l.subscribed).map((l) => l.listToken)))
      toast.add({ title: "Preferences saved", type: "success" })
    } catch (err) {
      setError(err)
    } finally {
      setPending(false)
    }
  }

  return (
    <form
      onSubmit={(event) => {
        event.preventDefault()
        void save(Array.from(selected))
      }}
    >
      <FieldGroup>
        <FormError error={error} />
        <FieldSet>
          <FieldLegend variant="label">Lists for {prefs.emailMasked}</FieldLegend>
          <FieldDescription>Choose which emails you want to receive.</FieldDescription>
          <FieldGroup className="gap-3">
            {prefs.lists.map((list) => (
              <Field key={list.listToken} orientation="horizontal">
                <Checkbox
                  id={`list-${list.listToken}`}
                  checked={selected.has(list.listToken)}
                  onCheckedChange={(checked) => toggle(list.listToken, !!checked)}
                />
                <FieldLabel htmlFor={`list-${list.listToken}`} className="font-normal">
                  {list.name}
                </FieldLabel>
              </Field>
            ))}
          </FieldGroup>
        </FieldSet>
        <Field>
          <Button type="submit" disabled={pending}>
            {pending && <Spinner data-icon="inline-start" />}
            Save preferences
          </Button>
          <Button type="button" variant="ghost" disabled={pending} onClick={() => void save([])}>
            Unsubscribe from everything
          </Button>
        </Field>
      </FieldGroup>
    </form>
  )
}
