"use client"

import * as React from "react"
import Link from "next/link"
import {
  Controller,
  useFieldArray,
  useFormState,
  useWatch,
  type Control,
  type FieldError as FormFieldError,
  type UseFormReturn,
} from "react-hook-form"
import { ArrowDownIcon, ArrowUpIcon, ExternalLinkIcon, PlusIcon, Trash2Icon } from "lucide-react"

import { Button } from "@/components/ui/button"
import {
  Field,
  FieldContent,
  FieldDescription,
  FieldError,
  FieldGroup,
  FieldLabel,
  FieldLegend,
  FieldSet,
  FieldTitle,
} from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { RadioGroup, RadioGroupItem } from "@/components/ui/radio-group"
import { Select, SelectContent, SelectGroup, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select"
import { Switch } from "@/components/ui/switch"
import { GraphQLRequestError } from "@/lib/graphql/errors"
import { useSdkQuery } from "@/lib/graphql/hooks"
import { brandHref } from "@/lib/routes"
import {
  emptyField,
  FIELD_KINDS,
  hasOptions,
  KIND_LABEL,
  MAX_FIELDS,
  MAX_OPTIONS,
  routeServerErrors,
  SUBSCRIBE_MODES,
  type FormValues,
} from "./form-utils"

type ArrayError = (FormFieldError & { root?: FormFieldError }) | undefined

/** Message of an array-level error, which the resolver puts on `root` once the array has rows. */
const arrayMessage = (e: unknown) => (e as ArrayError)?.root?.message ?? (e as ArrayError)?.message

/** Show VALIDATION errors of a create/update on the matching editor inputs. */
export function applyServerErrors(form: UseFormReturn<FormValues>, error: Error) {
  if (!(error instanceof GraphQLRequestError)) return
  for (const e of routeServerErrors(error.fieldErrors, form.getValues("fields"))) {
    form.setError(e.path as Parameters<typeof form.setError>[0], { type: "server", message: e.message })
  }
}

function MoveButtons({
  index,
  count,
  move,
  remove,
  noun,
}: {
  index: number
  count: number
  move: (from: number, to: number) => void
  remove: (index: number) => void
  noun: string
}) {
  return (
    <div className="flex shrink-0 items-center gap-1">
      {index > 0 && (
        <Button type="button" variant="ghost" size="icon-sm" aria-label={`Move ${noun} up`} onClick={() => move(index, index - 1)}>
          <ArrowUpIcon />
        </Button>
      )}
      {index < count - 1 && (
        <Button
          type="button"
          variant="ghost"
          size="icon-sm"
          aria-label={`Move ${noun} down`}
          onClick={() => move(index, index + 1)}
        >
          <ArrowDownIcon />
        </Button>
      )}
      <Button type="button" variant="ghost" size="icon-sm" aria-label={`Remove ${noun}`} onClick={() => remove(index)}>
        <Trash2Icon />
      </Button>
    </div>
  )
}

function OptionsEditor({ control, index, idPrefix }: { control: Control<FormValues>; index: number; idPrefix: string }) {
  const { fields, append, move, remove } = useFieldArray({ control, name: `fields.${index}.options` })
  const { errors } = useFormState({ control, name: `fields.${index}.options` })
  const message = arrayMessage(errors.fields?.[index]?.options)

  return (
    <FieldSet className="gap-3 rounded-lg bg-muted/50 p-3">
      <FieldLegend variant="label" className="mb-0">
        Options
      </FieldLegend>
      <FieldDescription>
        The value is what your server submits and what is stored. The label is optional. {fields.length} of {MAX_OPTIONS}.
      </FieldDescription>
      {fields.map((option, j) => (
        <div key={option.id} className="flex items-start gap-2">
          <div className="grid flex-1 gap-2 sm:grid-cols-2">
            <Controller
              control={control}
              name={`fields.${index}.options.${j}.value`}
              render={({ field, fieldState }) => (
                <Field data-invalid={fieldState.invalid || undefined}>
                  <Input
                    id={`${idPrefix}-f${index}-o${j}-value`}
                    placeholder="Value"
                    aria-label={`Option ${j + 1} value`}
                    aria-invalid={fieldState.invalid}
                    {...field}
                  />
                  <FieldError errors={[fieldState.error]} />
                </Field>
              )}
            />
            <Controller
              control={control}
              name={`fields.${index}.options.${j}.label`}
              render={({ field, fieldState }) => (
                <Field data-invalid={fieldState.invalid || undefined}>
                  <Input
                    id={`${idPrefix}-f${index}-o${j}-label`}
                    placeholder="Label (optional)"
                    aria-label={`Option ${j + 1} label`}
                    aria-invalid={fieldState.invalid}
                    {...field}
                  />
                  <FieldError errors={[fieldState.error]} />
                </Field>
              )}
            />
          </div>
          <MoveButtons index={j} count={fields.length} move={move} remove={remove} noun="option" />
        </div>
      ))}
      {message && <FieldError>{message}</FieldError>}
      {fields.length < MAX_OPTIONS && (
        <div>
          <Button type="button" variant="outline" size="sm" onClick={() => append({ value: "", label: "" })}>
            <PlusIcon data-icon="inline-start" />
            Add option
          </Button>
        </div>
      )}
    </FieldSet>
  )
}

function FieldRow({
  form,
  index,
  count,
  move,
  remove,
  brandId,
  idPrefix,
}: {
  form: UseFormReturn<FormValues>
  index: number
  count: number
  move: (from: number, to: number) => void
  remove: (index: number) => void
  brandId: string
  idPrefix: string
}) {
  const { control } = form
  const kind = useWatch({ control, name: `fields.${index}.kind` })
  const name = useWatch({ control, name: `fields.${index}.name` })
  const listId = useWatch({ control, name: "listId" })
  const id = (attr: string) => `${idPrefix}-f${index}-${attr}`

  return (
    <FieldSet className="gap-4 rounded-xl border p-4">
      <div className="flex items-center justify-between gap-2">
        <FieldLegend variant="label" className="mb-0 truncate">
          {name.trim() || `Field ${index + 1}`}
          <span className="ml-2 font-normal text-muted-foreground">{KIND_LABEL[kind]}</span>
        </FieldLegend>
        <MoveButtons index={index} count={count} move={move} remove={remove} noun="field" />
      </div>
      <FieldGroup className="grid gap-4 sm:grid-cols-2">
        <Controller
          control={control}
          name={`fields.${index}.name`}
          render={({ field, fieldState }) => (
            <Field data-invalid={fieldState.invalid || undefined}>
              <FieldLabel htmlFor={id("name")}>Name</FieldLabel>
              <Input id={id("name")} placeholder="company" aria-invalid={fieldState.invalid} {...field} />
              <FieldDescription>The key your server sends the value under.</FieldDescription>
              <FieldError errors={[fieldState.error]} />
            </Field>
          )}
        />
        <Controller
          control={control}
          name={`fields.${index}.label`}
          render={({ field, fieldState }) => (
            <Field data-invalid={fieldState.invalid || undefined}>
              <FieldLabel htmlFor={id("label")}>Label</FieldLabel>
              <Input id={id("label")} placeholder="Company" aria-invalid={fieldState.invalid} {...field} />
              <FieldError errors={[fieldState.error]} />
            </Field>
          )}
        />
        <Controller
          control={control}
          name={`fields.${index}.kind`}
          render={({ field }) => (
            <Field>
              <FieldLabel htmlFor={id("kind")}>Kind</FieldLabel>
              <Select
                items={FIELD_KINDS}
                value={field.value}
                onValueChange={(v) => {
                  if (!v) return
                  field.onChange(v)
                  if (hasOptions(v) && form.getValues(`fields.${index}.options`).length === 0) {
                    form.setValue(`fields.${index}.options`, [{ value: "", label: "" }])
                  }
                }}
              >
                <SelectTrigger id={id("kind")} className="w-full">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectGroup>
                    {FIELD_KINDS.map((k) => (
                      <SelectItem key={k.value} value={k.value}>
                        {k.label}
                      </SelectItem>
                    ))}
                  </SelectGroup>
                </SelectContent>
              </Select>
            </Field>
          )}
        />
        <Controller
          control={control}
          name={`fields.${index}.placeholder`}
          render={({ field, fieldState }) => (
            <Field data-invalid={fieldState.invalid || undefined}>
              <FieldLabel htmlFor={id("placeholder")}>Placeholder</FieldLabel>
              <Input id={id("placeholder")} aria-invalid={fieldState.invalid} {...field} />
              <FieldError errors={[fieldState.error]} />
            </Field>
          )}
        />
        <Controller
          control={control}
          name={`fields.${index}.hint`}
          render={({ field, fieldState }) => (
            <Field data-invalid={fieldState.invalid || undefined} className="sm:col-span-2">
              <FieldLabel htmlFor={id("hint")}>Hint</FieldLabel>
              <Input id={id("hint")} placeholder="Help text shown with the field" aria-invalid={fieldState.invalid} {...field} />
              <FieldError errors={[fieldState.error]} />
            </Field>
          )}
        />
        <Controller
          control={control}
          name={`fields.${index}.required`}
          render={({ field }) => (
            <Field orientation="horizontal">
              <FieldContent>
                <FieldLabel htmlFor={id("required")}>Required</FieldLabel>
                <FieldDescription>
                  {kind === "CHECKBOX" ? "The box must be ticked." : "Submissions without a value are rejected."}
                </FieldDescription>
              </FieldContent>
              <Switch id={id("required")} checked={field.value} onCheckedChange={field.onChange} />
            </Field>
          )}
        />
        <Controller
          control={control}
          name={`fields.${index}.syncToList`}
          render={({ field, fieldState }) => (
            <Field orientation="horizontal" data-invalid={fieldState.invalid || undefined}>
              <FieldContent>
                <FieldLabel htmlFor={id("sync")}>Copy to list field</FieldLabel>
                <FieldDescription>
                  When the submitter is subscribed, save the value in the list&apos;s {kind === "DATE" ? "Date" : "Text"}{" "}
                  field of the same name.
                </FieldDescription>
                <FieldError errors={[fieldState.error]} />
                {fieldState.error && listId && (
                  <Link
                    href={brandHref(brandId, `lists/${encodeURIComponent(listId)}?tab=fields`)}
                    target="_blank"
                    rel="noreferrer"
                    className="inline-flex items-center gap-1 text-sm underline underline-offset-4"
                  >
                    Open the list&apos;s custom fields
                    <ExternalLinkIcon className="size-3.5" />
                  </Link>
                )}
              </FieldContent>
              <Switch id={id("sync")} checked={field.value} onCheckedChange={field.onChange} />
            </Field>
          )}
        />
      </FieldGroup>
      {hasOptions(kind) && <OptionsEditor control={control} index={index} idPrefix={idPrefix} />}
    </FieldSet>
  )
}

/** Name, list, subscribe mode and fields of a form; shared by the dialog and the Settings tab. */
export function FormEditor({
  form,
  brandId,
  idPrefix,
}: {
  form: UseFormReturn<FormValues>
  brandId: string
  idPrefix: string
}) {
  const { control } = form
  const { fields, append, move, remove } = useFieldArray({ control, name: "fields" })
  const { errors } = useFormState({ control, name: "fields" })
  const fieldsMessage = arrayMessage(errors.fields)

  const { data, isPending } = useSdkQuery("FormListOptions", { brandId })
  const lists = data?.brand?.lists.nodes ?? []
  const listItems = [{ label: "No list", value: null as string | null }, ...lists.map((l) => ({ label: l.name, value: l.id }))]

  return (
    <FieldGroup>
      <Controller
        control={control}
        name="name"
        render={({ field, fieldState }) => (
          <Field data-invalid={fieldState.invalid || undefined}>
            <FieldLabel htmlFor={`${idPrefix}-name`}>Name</FieldLabel>
            <Input id={`${idPrefix}-name`} placeholder="Contact form" aria-invalid={fieldState.invalid} {...field} />
            <FieldError errors={[fieldState.error]} />
          </Field>
        )}
      />
      <Controller
        control={control}
        name="listId"
        render={({ field, fieldState }) => (
          <Field data-invalid={fieldState.invalid || undefined}>
            <FieldLabel htmlFor={`${idPrefix}-list`}>List</FieldLabel>
            <Select
              items={listItems}
              value={field.value}
              onValueChange={(v) => field.onChange(v ?? null)}
              disabled={isPending}
            >
              <SelectTrigger id={`${idPrefix}-list`} className="w-full" aria-invalid={fieldState.invalid}>
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectGroup>
                  {listItems.map((item) => (
                    <SelectItem key={item.value ?? "none"} value={item.value}>
                      {item.label}
                    </SelectItem>
                  ))}
                </SelectGroup>
              </SelectContent>
            </Select>
            <FieldDescription>Submitters are subscribed to this list. Required unless the mode is Never.</FieldDescription>
            <FieldError errors={[fieldState.error]} />
          </Field>
        )}
      />
      <Controller
        control={control}
        name="subscribeMode"
        render={({ field }) => (
          <FieldSet>
            <FieldLegend variant="label">Subscribe the submitter</FieldLegend>
            <RadioGroup value={field.value} onValueChange={field.onChange} className="grid gap-2 sm:grid-cols-3">
              {SUBSCRIBE_MODES.map((m) => (
                <FieldLabel key={m.value} htmlFor={`${idPrefix}-mode-${m.value}`}>
                  <Field orientation="horizontal">
                    <FieldContent>
                      <FieldTitle>{m.label}</FieldTitle>
                      <FieldDescription>{m.description}</FieldDescription>
                    </FieldContent>
                    <RadioGroupItem value={m.value} id={`${idPrefix}-mode-${m.value}`} />
                  </Field>
                </FieldLabel>
              ))}
            </RadioGroup>
          </FieldSet>
        )}
      />
      <FieldSet>
        <FieldLegend variant="label">Fields</FieldLegend>
        <FieldDescription>
          Email, name, locale and message are built in. Add the other values your server sends.
        </FieldDescription>
        {fields.map((f, i) => (
          <FieldRow
            key={f.id}
            form={form}
            index={i}
            count={fields.length}
            move={move}
            remove={remove}
            brandId={brandId}
            idPrefix={idPrefix}
          />
        ))}
        {fieldsMessage && <FieldError>{fieldsMessage}</FieldError>}
        {fields.length < MAX_FIELDS && (
          <div>
            <Button type="button" variant="outline" size="sm" onClick={() => append(emptyField())}>
              <PlusIcon data-icon="inline-start" />
              Add field
            </Button>
          </div>
        )}
      </FieldSet>
    </FieldGroup>
  )
}
