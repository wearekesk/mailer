import { Suspense } from "react"
import type { Metadata } from "next"

import { AuthFallback } from "@/components/auth/auth-fallback"
import { ResetPasswordForm } from "@/components/auth/reset-password-form"

export const metadata: Metadata = { title: "Reset password" }

export default function Page() {
  return (
    <Suspense fallback={<AuthFallback />}>
      <ResetPasswordForm />
    </Suspense>
  )
}
