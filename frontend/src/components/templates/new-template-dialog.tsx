"use client"

import * as React from "react"
import { useRouter } from "next/navigation"
import { Controller, useForm } from "react-hook-form"
import { zodResolver } from "@hookform/resolvers/zod"
import { PlusIcon } from "lucide-react"
import { z } from "zod"

import { Button } from "@/components/ui/button"
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog"
import { Field, FieldError, FieldGroup, FieldLabel } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Spinner } from "@/components/ui/spinner"
import { useSdkMutation } from "@/lib/graphql/hooks"
import { brandHref } from "@/lib/routes"

const schema = z.object({ name: z.string().trim().min(1, "Give the template a name").max(200) })
type Values = z.infer<typeof schema>

export function NewTemplateForm({ brandId, onCancel }: { brandId: string; onCancel?: () => void }) {
  const router = useRouter()
  const form = useForm<Values>({ resolver: zodResolver(schema), defaultValues: { name: "" } })
  const create = useSdkMutation("TemplatesCreate", {
    invalidate: ["TemplatesGallery"],
    onSuccess: (res) =>
      router.push(brandHref(brandId, `templates/${encodeURIComponent(res.createTemplate.id)}/edit`)),
  })

  return (
    <form
      onSubmit={form.handleSubmit((values) => create.mutate({ brandId, input: { name: values.name } }))}
      className="flex flex-col gap-6"
    >
      <FieldGroup>
        <Controller
          control={form.control}
          name="name"
          render={({ field, fieldState }) => (
            <Field data-invalid={fieldState.invalid || undefined}>
              <FieldLabel htmlFor="template-name">Name</FieldLabel>
              <Input
                id="template-name"
                placeholder="Monthly newsletter"
                autoFocus
                aria-invalid={fieldState.invalid || undefined}
                {...field}
              />
              <FieldError errors={[fieldState.error]} />
            </Field>
          )}
        />
      </FieldGroup>
      <Field orientation="horizontal" className="justify-end">
        {onCancel ? (
          <Button type="button" variant="outline" onClick={onCancel}>
            Cancel
          </Button>
        ) : (
          <DialogClose render={<Button type="button" variant="outline" />}>Cancel</DialogClose>
        )}
        <Button type="submit" disabled={create.isPending}>
          {create.isPending && <Spinner data-icon="inline-start" />}
          Create & open editor
        </Button>
      </Field>
    </form>
  )
}

export function NewTemplateDialog({ brandId }: { brandId: string }) {
  return (
    <Dialog>
      <DialogTrigger render={<Button />}>
        <PlusIcon data-icon="inline-start" />
        New template
      </DialogTrigger>
      <DialogContent className="sm:max-w-md">
        <DialogHeader>
          <DialogTitle>New template</DialogTitle>
          <DialogDescription>You&apos;ll design it in the drag-and-drop editor next.</DialogDescription>
        </DialogHeader>
        <NewTemplateForm brandId={brandId} />
      </DialogContent>
    </Dialog>
  )
}
