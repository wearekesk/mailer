import { Suspense } from "react"
import type { Metadata } from "next"

import { AuthFallback } from "@/components/auth/auth-fallback"
import { LoginForm } from "@/components/auth/login-form"

export const metadata: Metadata = { title: "Sign in" }

export default function Page() {
  return (
    <Suspense fallback={<AuthFallback />}>
      <LoginForm />
    </Suspense>
  )
}
