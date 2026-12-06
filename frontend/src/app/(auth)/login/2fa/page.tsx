import { Suspense } from "react"
import type { Metadata } from "next"

import { AuthFallback } from "@/components/auth/auth-fallback"
import { TwoFactorForm } from "@/components/auth/two-factor-form"

export const metadata: Metadata = { title: "Two-factor authentication" }

export default function Page() {
  return (
    <Suspense fallback={<AuthFallback />}>
      <TwoFactorForm />
    </Suspense>
  )
}
