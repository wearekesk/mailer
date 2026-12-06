"use client"

import * as React from "react"
import Link from "next/link"
import { useRouter } from "next/navigation"
import { Controller, useForm } from "react-hook-form"
import { zodResolver } from "@hookform/resolvers/zod"
import { ArrowRightIcon } from "lucide-react"
import { z } from "zod"

import { PageBody, PageHeader } from "@/components/page-header"
import { SetBreadcrumbs } from "@/components/shell/breadcrumbs"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "@/components/ui/card"
import { Field, FieldDescription, FieldError, FieldGroup, FieldLabel } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Select, SelectContent, SelectGroup, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select"
import { Skeleton } from "@/components/ui/skeleton"
import { Spinner } from "@/components/ui/spinner"
import { MergeTagInput, PERSONALIZE_HINT, useMergeTagOptions } from "@/components/email-editor/merge-tag-picker"
import { useSdkMutation, useSdkQuery } from "@/lib/graphql/hooks"
import { brandHref } from "@/lib/routes"

const schema = z.object({
  title: z.string().trim().min(1, "Give the campaign an internal name."),
  subject: z.string().trim().min(1, "A subject line is required."),
  fromName: z.string().trim().min(1, "Sender name is required."),
  fromEmail: z.email("Enter a valid email address."),
  replyTo: z.email("Enter a valid email address."),
  templateId: z.string().nullable(),
})

type FormValues = z.infer<typeof schema>

export function CampaignNew({ brandId }: { brandId: string }) {
  const router = useRouter()
  const { data, isPending } = useSdkQuery("CampaignNewDefaults", { brandId })
  const brand = data?.brand

  const tags = useMergeTagOptions(brandId)
  const form = useForm<FormValues>({
    resolver: zodResolver(schema),
    defaultValues: { title: "", subject: "", fromName: "", fromEmail: "", replyTo: "", templateId: null },
  })

  // Prefill sender details once the brand defaults arrive.
  const { reset, getValues } = form
  React.useEffect(() => {
    if (!brand) return
    const current = getValues()
    reset({
      ...current,
      fromName: current.fromName || brand.fromName || "",
      fromEmail: current.fromEmail || brand.fromEmail || "",
      replyTo: current.replyTo || brand.replyTo || brand.fromEmail || "",
    })
  }, [brand, reset, getValues])

  const create = useSdkMutation("CampaignCreate", {
    invalidate: ["CampaignList"],
    onSuccess: (res) =>
      router.push(brandHref(brandId, `campaigns/${encodeURIComponent(res.createCampaign.id)}/edit?step=content`)),
  })

  const templateItems = [
    { label: "Blank email", value: null as string | null },
    ...(brand?.templates.nodes ?? []).map((t) => ({ label: t.name, value: t.id as string | null })),
  ]

  function onSubmit(values: FormValues) {
    create.mutate({
      brandId,
      input: {
        title: values.title,
        subject: values.subject,
        fromName: values.fromName,
        fromEmail: values.fromEmail,
        replyTo: values.replyTo,
        templateId: values.templateId ?? undefined,
      },
    })
  }

  const text = (name: Exclude<keyof FormValues, "templateId">, label: string, opts?: { type?: string; description?: string; placeholder?: string }) => (
    <Controller
      name={name}
      control={form.control}
      render={({ field, fieldState }) => (
        <Field data-invalid={fieldState.invalid || undefined}>
          <FieldLabel htmlFor={`campaign-${name}`}>{label}</FieldLabel>
          <Input
            id={`campaign-${name}`}
            type={opts?.type ?? "text"}
            placeholder={opts?.placeholder}
            aria-invalid={fieldState.invalid || undefined}
            {...field}
            value={field.value ?? ""}
          />
          {opts?.description && <FieldDescription>{opts.description}</FieldDescription>}
          <FieldError errors={[fieldState.error]} />
        </Field>
      )}
    />
  )

  return (
    <PageBody className="max-w-3xl">
      <SetBreadcrumbs brandId={brandId}
        items={[
          { label: "Campaigns", href: brandHref(brandId, "campaigns") },
          { label: "New campaign" },
        ]}
      />
      <PageHeader title="New campaign" description="Start with the basics. You'll design the email next." />
      <form onSubmit={form.handleSubmit(onSubmit)}>
        <Card>
          <CardHeader>
            <CardTitle>Details</CardTitle>
            <CardDescription>What subscribers see in their inbox.</CardDescription>
          </CardHeader>
          <CardContent>
            {isPending ? (
              <div className="flex flex-col gap-4">
                {Array.from({ length: 4 }).map((_, i) => (
                  <Skeleton key={i} className="h-14" />
                ))}
              </div>
            ) : (
              <FieldGroup>
                {text("title", "Campaign name", {
                  placeholder: "December newsletter",
                  description: "Internal only — subscribers never see this.",
                })}
                <Controller
                name="subject"
                control={form.control}
                render={({ field, fieldState }) => (
                  <Field data-invalid={fieldState.invalid || undefined}>
                    <FieldLabel htmlFor="campaign-subject">Subject line</FieldLabel>
                    <MergeTagInput
                      id="campaign-subject"
                      ref={field.ref}
                      name={field.name}
                      value={field.value}
                      onValueChange={field.onChange}
                      onBlur={field.onBlur}
                      tags={tags}
                      placeholder="Our biggest update of the year"
                      aria-invalid={fieldState.invalid || undefined}
                    />
                    <FieldDescription>{PERSONALIZE_HINT}</FieldDescription>
                    <FieldError errors={[fieldState.error]} />
                  </Field>
                )}
              />
                <div className="grid gap-4 md:grid-cols-2">
                  {text("fromName", "From name")}
                  {text("fromEmail", "From email", { type: "email" })}
                </div>
                {text("replyTo", "Reply-to", { type: "email" })}
                <Controller
                  name="templateId"
                  control={form.control}
                  render={({ field }) => (
                    <Field>
                      <FieldLabel htmlFor="campaign-template">Start from</FieldLabel>
                      <Select items={templateItems} value={field.value} onValueChange={(v) => field.onChange(v ?? null)}>
                        <SelectTrigger id="campaign-template" className="w-full">
                          <SelectValue />
                        </SelectTrigger>
                        <SelectContent>
                          <SelectGroup>
                            {templateItems.map((item) => (
                              <SelectItem key={item.value ?? "blank"} value={item.value}>
                                {item.label}
                              </SelectItem>
                            ))}
                          </SelectGroup>
                        </SelectContent>
                      </Select>
                      <FieldDescription>Copy the design of a saved template, or start blank.</FieldDescription>
                    </Field>
                  )}
                />
              </FieldGroup>
            )}
          </CardContent>
          <CardFooter className="justify-end gap-2">
            <Button variant="ghost" render={<Link href={brandHref(brandId, "campaigns")} />} nativeButton={false}>
              Cancel
            </Button>
            <Button type="submit" disabled={create.isPending || isPending}>
              {create.isPending && <Spinner data-icon="inline-start" />}
              Continue to design
              <ArrowRightIcon data-icon="inline-end" />
            </Button>
          </CardFooter>
        </Card>
      </form>
    </PageBody>
  )
}
