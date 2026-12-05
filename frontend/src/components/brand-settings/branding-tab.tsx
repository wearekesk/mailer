"use client"

import * as React from "react"
import { ImageIcon, Trash2Icon, UploadIcon } from "lucide-react"

import { ConfirmDialog } from "@/components/confirm-dialog"
import { Avatar, AvatarFallback, AvatarImage } from "@/components/ui/avatar"
import { Button } from "@/components/ui/button"
import {
  Card,
  CardContent,
  CardDescription,
  CardFooter,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"
import { Field, FieldDescription, FieldLabel } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Spinner } from "@/components/ui/spinner"
import type { BrandSettingsFieldsFragment } from "@/gql/sdk"
import { initials } from "@/lib/format"
import { useSdkMutation } from "@/lib/graphql/hooks"

const MAX_BYTES = 5 * 1024 * 1024

export function BrandingTab({ brand }: { brand: BrandSettingsFieldsFragment }) {
  const [file, setFile] = React.useState<File | null>(null)
  const [error, setError] = React.useState<string | null>(null)
  const [preview, setPreview] = React.useState<string | null>(null)
  const inputRef = React.useRef<HTMLInputElement>(null)
  const [confirmDelete, setConfirmDelete] = React.useState(false)

  // Revoke object URLs when the preview changes or the tab unmounts.
  React.useEffect(() => {
    if (!preview) return
    return () => URL.revokeObjectURL(preview)
  }, [preview])

  const invalidate = ["BrandSettings", "ShellBrands", "BrandsOverview"] as const
  const upload = useSdkMutation("BrandSettingsUploadLogo", {
    invalidate: [...invalidate],
    successMessage: "Logo updated",
    onSuccess: () => {
      setFile(null)
      setPreview(null)
      if (inputRef.current) inputRef.current.value = ""
    },
  })
  const remove = useSdkMutation("BrandSettingsDeleteLogo", {
    invalidate: [...invalidate],
    successMessage: "Logo removed",
  })

  function onFileChange(event: React.ChangeEvent<HTMLInputElement>) {
    const next = event.target.files?.[0] ?? null
    setError(null)
    if (next && !next.type.startsWith("image/")) {
      setError("Choose an image file (PNG, JPG, SVG or WebP).")
      setFile(null)
      setPreview(null)
      return
    }
    if (next && next.size > MAX_BYTES) {
      setError("Logos must be 5 MB or smaller.")
      setFile(null)
      setPreview(null)
      return
    }
    setPreview(next ? URL.createObjectURL(next) : null)
    setFile(next)
  }

  const shown = preview ?? brand.logoUrl

  return (
    <Card>
      <CardHeader>
        <CardTitle>Branding</CardTitle>
        <CardDescription>
          The logo appears on hosted subscribe, unsubscribe and preference pages.
        </CardDescription>
      </CardHeader>
      <CardContent className="flex flex-col gap-6 sm:flex-row sm:items-start">
        <Avatar className="size-24 rounded-xl">
          {shown && <AvatarImage src={shown} alt={`${brand.name} logo`} className="object-contain" />}
          <AvatarFallback className="rounded-xl text-2xl">
            {shown ? <ImageIcon /> : initials(brand.name)}
          </AvatarFallback>
        </Avatar>
        <Field data-invalid={error ? true : undefined} className="max-w-sm">
          <FieldLabel htmlFor="brand-logo">Logo image</FieldLabel>
          <Input
            ref={inputRef}
            id="brand-logo"
            type="file"
            accept="image/png,image/jpeg,image/svg+xml,image/webp,image/gif"
            aria-invalid={error ? true : undefined}
            onChange={onFileChange}
          />
          <FieldDescription>{error ?? "PNG, JPG, SVG or WebP up to 5 MB. Square images work best."}</FieldDescription>
        </Field>
      </CardContent>
      <CardFooter className="justify-end gap-2 border-t">
        {brand.logoUrl && (
          <Button variant="outline" onClick={() => setConfirmDelete(true)} disabled={remove.isPending}>
            <Trash2Icon data-icon="inline-start" />
            Remove logo
          </Button>
        )}
        <Button onClick={() => file && upload.mutate({ id: brand.id, file })} disabled={!file || upload.isPending}>
          {upload.isPending ? <Spinner data-icon="inline-start" /> : <UploadIcon data-icon="inline-start" />}
          Upload logo
        </Button>
      </CardFooter>
      <ConfirmDialog
        open={confirmDelete}
        onOpenChange={setConfirmDelete}
        title="Remove the logo?"
        description="Public pages will show the brand name instead."
        confirmLabel="Remove"
        onConfirm={() => remove.mutateAsync({ id: brand.id })}
      />
    </Card>
  )
}
