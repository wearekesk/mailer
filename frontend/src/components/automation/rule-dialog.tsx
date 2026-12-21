"use client"

import * as React from "react"
import { zodResolver } from "@hookform/resolvers/zod"
import { Controller, useForm, useWatch } from "react-hook-form"
import { z } from "zod"

import { Button } from "@/components/ui/button"
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"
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
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import { Spinner } from "@/components/ui/spinner"
import type { AutomationRuleFieldsFragment, SchemaRuleAction, SchemaRuleTrigger } from "@/gql/sdk"
import { useSdkMutation } from "@/lib/graphql/hooks"

export const TRIGGERS: { value: SchemaRuleTrigger; label: string; description: string }[] = [
  { value: "SUBSCRIBE", label: "Someone subscribes", description: "A new subscriber joins a list." },
  { value: "UNSUBSCRIBE", label: "Someone unsubscribes", description: "A subscriber leaves a list." },
  { value: "CAMPAIGN_SENDING", label: "Campaign starts sending", description: "A campaign begins delivery." },
  { value: "CAMPAIGN_SENT", label: "Campaign finished", description: "A campaign has been fully sent." },
  { value: "FORM_SUBMITTED", label: "Form submitted", description: "A form stores a new submission." },
]

export const ACTIONS: { value: SchemaRuleAction; label: string; description: string }[] = [
  { value: "NOTIFY", label: "Email me", description: "Send a notification email." },
  { value: "WEBHOOK", label: "Call a webhook", description: "POST the event as JSON to a URL." },
]

const schema = z
  .object({
    trigger: z.enum(["SUBSCRIBE", "UNSUBSCRIBE", "CAMPAIGN_SENDING", "CAMPAIGN_SENT", "FORM_SUBMITTED"]),
    action: z.enum(["NOTIFY", "WEBHOOK"]),
    notificationEmail: z.string(),
    webhookUrl: z.string(),
    listId: z.string().nullable(),
    autoresponderId: z.string().nullable(),
    formId: z.string().nullable(),
  })
  .superRefine((v, ctx) => {
    if (v.action === "NOTIFY" && !z.email().safeParse(v.notificationEmail).success) {
      ctx.addIssue({ code: "custom", path: ["notificationEmail"], message: "Enter a valid email" })
    }
    if (v.action === "WEBHOOK" && !z.url({ protocol: /^https?$/ }).safeParse(v.webhookUrl).success) {
      ctx.addIssue({ code: "custom", path: ["webhookUrl"], message: "Enter an http(s) URL" })
    }
  })

type Values = z.infer<typeof schema>

export function RuleDialog({
  brandId,
  open,
  onOpenChange,
  rule,
  lists,
  autoresponders,
  forms,
}: {
  brandId: string
  open: boolean
  onOpenChange: (open: boolean) => void
  rule: AutomationRuleFieldsFragment | null
  lists: { id: string; name: string }[]
  autoresponders: { id: string; name: string }[]
  /** Forms to limit a FORM_SUBMITTED rule to; null (no forms:read) hides that trigger. */
  forms: { id: string; name: string }[] | null
}) {
  const form = useForm<Values>({
    resolver: zodResolver(schema),
    values: {
      trigger: (rule?.trigger as SchemaRuleTrigger) ?? "SUBSCRIBE",
      action: (rule?.action as SchemaRuleAction) ?? "NOTIFY",
      notificationEmail: rule?.notificationEmail ?? "",
      webhookUrl: rule?.webhookUrl ?? "",
      listId: rule?.list?.id ?? null,
      autoresponderId: rule?.autoresponder?.id ?? null,
      formId: rule?.form?.id ?? null,
    },
  })
  const close = () => onOpenChange(false)
  const create = useSdkMutation("AutomationCreateRule", {
    invalidate: ["AutomationOverview"],
    successMessage: "Rule created",
    onSuccess: close,
  })
  const update = useSdkMutation("AutomationUpdateRule", {
    invalidate: ["AutomationOverview"],
    successMessage: "Rule updated",
    onSuccess: close,
  })
  const pending = create.isPending || update.isPending
  const action = useWatch({ control: form.control, name: "action" })
  const trigger = useWatch({ control: form.control, name: "trigger" })

  const onSubmit = form.handleSubmit((v) => {
    const input = {
      trigger: v.trigger,
      action: v.action,
      notificationEmail: v.action === "NOTIFY" ? v.notificationEmail : null,
      webhookUrl: v.action === "WEBHOOK" ? v.webhookUrl : null,
      listId: v.listId,
      autoresponderId: v.autoresponderId,
      formId: v.trigger === "FORM_SUBMITTED" ? v.formId : null,
    }
    if (rule) update.mutate({ id: rule.id, input })
    else create.mutate({ brandId, input })
  })

  const listItems = [{ label: "Any list", value: null as string | null }, ...lists.map((l) => ({ label: l.name, value: l.id }))]
  const arItems = [
    { label: "Any autoresponder", value: null as string | null },
    ...autoresponders.map((a) => ({ label: a.name, value: a.id })),
  ]
  // FORM_SUBMITTED rules need forms:read on the server.
  const triggers = TRIGGERS.filter((t) => t.value !== "FORM_SUBMITTED" || forms !== null)
  const formItems = [
    { label: "Any form", value: null as string | null },
    ...(forms ?? []).map((f) => ({ label: f.name, value: f.id })),
  ]

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="sm:max-w-xl">
        <form onSubmit={onSubmit} className="flex flex-col gap-6">
          <DialogHeader>
            <DialogTitle>{rule ? "Edit rule" : "New rule"}</DialogTitle>
            <DialogDescription>When something happens, Mailer notifies you or calls your system.</DialogDescription>
          </DialogHeader>
          <FieldGroup>
            <Controller
              name="trigger"
              control={form.control}
              render={({ field }) => (
                <FieldSet>
                  <FieldLegend variant="label">When</FieldLegend>
                  <RadioGroup value={field.value} onValueChange={field.onChange} className="grid gap-2 sm:grid-cols-2">
                    {triggers.map((t) => (
                      <FieldLabel key={t.value} htmlFor={`trigger-${t.value}`}>
                        <Field orientation="horizontal">
                          <FieldContent>
                            <FieldTitle>{t.label}</FieldTitle>
                            <FieldDescription>{t.description}</FieldDescription>
                          </FieldContent>
                          <RadioGroupItem value={t.value} id={`trigger-${t.value}`} />
                        </Field>
                      </FieldLabel>
                    ))}
                  </RadioGroup>
                </FieldSet>
              )}
            />
            <Controller
              name="action"
              control={form.control}
              render={({ field }) => (
                <FieldSet>
                  <FieldLegend variant="label">Then</FieldLegend>
                  <RadioGroup value={field.value} onValueChange={field.onChange} className="grid gap-2 sm:grid-cols-2">
                    {ACTIONS.map((a) => (
                      <FieldLabel key={a.value} htmlFor={`action-${a.value}`}>
                        <Field orientation="horizontal">
                          <FieldContent>
                            <FieldTitle>{a.label}</FieldTitle>
                            <FieldDescription>{a.description}</FieldDescription>
                          </FieldContent>
                          <RadioGroupItem value={a.value} id={`action-${a.value}`} />
                        </Field>
                      </FieldLabel>
                    ))}
                  </RadioGroup>
                </FieldSet>
              )}
            />
            {action === "NOTIFY" ? (
              <Controller
                name="notificationEmail"
                control={form.control}
                render={({ field, fieldState }) => (
                  <Field data-invalid={fieldState.invalid}>
                    <FieldLabel htmlFor="rule-email">Notification email</FieldLabel>
                    <Input id="rule-email" type="email" aria-invalid={fieldState.invalid} {...field} />
                    <FieldError errors={[fieldState.error]} />
                  </Field>
                )}
              />
            ) : (
              <Controller
                name="webhookUrl"
                control={form.control}
                render={({ field, fieldState }) => (
                  <Field data-invalid={fieldState.invalid}>
                    <FieldLabel htmlFor="rule-webhook">Webhook URL</FieldLabel>
                    <Input
                      id="rule-webhook"
                      type="url"
                      placeholder="https://example.com/hooks/mailer"
                      aria-invalid={fieldState.invalid}
                      {...field}
                    />
                    <FieldDescription>Receives a JSON POST with the event details.</FieldDescription>
                    <FieldError errors={[fieldState.error]} />
                  </Field>
                )}
              />
            )}
            {trigger === "FORM_SUBMITTED" && forms && (
              <Controller
                name="formId"
                control={form.control}
                render={({ field }) => (
                  <Field>
                    <FieldLabel htmlFor="rule-form">Only for form</FieldLabel>
                    <Select items={formItems} value={field.value} onValueChange={(v) => field.onChange(v ?? null)}>
                      <SelectTrigger id="rule-form" className="w-full">
                        <SelectValue />
                      </SelectTrigger>
                      <SelectContent>
                        <SelectGroup>
                          {formItems.map((item) => (
                            <SelectItem key={item.value ?? "any"} value={item.value}>
                              {item.label}
                            </SelectItem>
                          ))}
                        </SelectGroup>
                      </SelectContent>
                    </Select>
                  </Field>
                )}
              />
            )}
            <div className="grid gap-4 sm:grid-cols-2">
              <Controller
                name="listId"
                control={form.control}
                render={({ field }) => (
                  <Field>
                    <FieldLabel htmlFor="rule-list">Only for list</FieldLabel>
                    <Select items={listItems} value={field.value} onValueChange={(v) => field.onChange(v ?? null)}>
                      <SelectTrigger id="rule-list" className="w-full">
                        <SelectValue />
                      </SelectTrigger>
                      <SelectContent>
                        <SelectGroup>
                          {listItems.map((item) => (
                            <SelectItem key={item.value ?? "any"} value={item.value}>
                              {item.label}
                            </SelectItem>
                          ))}
                        </SelectGroup>
                      </SelectContent>
                    </Select>
                  </Field>
                )}
              />
              <Controller
                name="autoresponderId"
                control={form.control}
                render={({ field }) => (
                  <Field>
                    <FieldLabel htmlFor="rule-ar">Only for autoresponder</FieldLabel>
                    <Select items={arItems} value={field.value} onValueChange={(v) => field.onChange(v ?? null)}>
                      <SelectTrigger id="rule-ar" className="w-full">
                        <SelectValue />
                      </SelectTrigger>
                      <SelectContent>
                        <SelectGroup>
                          {arItems.map((item) => (
                            <SelectItem key={item.value ?? "any"} value={item.value}>
                              {item.label}
                            </SelectItem>
                          ))}
                        </SelectGroup>
                      </SelectContent>
                    </Select>
                  </Field>
                )}
              />
            </div>
          </FieldGroup>
          <DialogFooter>
            <DialogClose render={<Button variant="outline" type="button" />}>Cancel</DialogClose>
            <Button type="submit" disabled={pending}>
              {pending && <Spinner data-icon="inline-start" />}
              {rule ? "Save rule" : "Create rule"}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}
