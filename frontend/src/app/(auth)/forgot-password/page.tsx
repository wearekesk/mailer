import { Suspense } from "react"
import type { Metadata } from "next"

import { AuthFallback } from "@/components/auth/auth-fallback"
import { ForgotPasswordForm } from "@/components/auth/forgot-password-form"

export const metadata: Metadata = { title: "Forgot password" }

export default function Page() {
  return (
    <Suspense fallback={<AuthFallback />}>
      <ForgotPasswordForm />
    </Suspense>
  )
}
