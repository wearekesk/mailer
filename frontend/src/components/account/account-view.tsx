"use client"

import * as React from "react"
import { TriangleAlertIcon } from "lucide-react"

import { PageBody, PageHeader } from "@/components/page-header"
import { SetBreadcrumbs } from "@/components/shell/breadcrumbs"
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert"
import { Skeleton } from "@/components/ui/skeleton"
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs"
import { errorMessage } from "@/lib/graphql/errors"
import { useSdkQuery } from "@/lib/graphql/hooks"
import { ApiKeyCard } from "./api-key-card"
import { MaintenanceCard } from "./maintenance-card"
import { PasswordCard } from "./password-card"
import { ProfileCard } from "./profile-card"
import { SesCard } from "./ses-card"
import { SessionsCard } from "./sessions-card"
import { TwoFactorCard } from "./two-factor-card"

export function AccountView() {
  const { data, isPending, error } = useSdkQuery("AccountMe", undefined)
  const me = data?.me
  const isOwner = me?.kind === "OWNER"

  return (
    <PageBody className="max-w-4xl">
      <SetBreadcrumbs items={[{ label: "Account" }]} />
      <PageHeader title="Account" description="Your profile, security and API access." />
      {error ? (
        <Alert variant="destructive">
          <TriangleAlertIcon />
          <AlertTitle>Couldn&apos;t load your account</AlertTitle>
          <AlertDescription>{errorMessage(error)}</AlertDescription>
        </Alert>
      ) : isPending || !me ? (
        <div className="flex flex-col gap-4">
          <Skeleton className="h-9 w-80" />
          <Skeleton className="h-96 rounded-xl" />
        </div>
      ) : (
        <Tabs defaultValue="profile" className="gap-6">
          <TabsList className="w-full justify-start overflow-x-auto md:w-fit">
            <TabsTrigger value="profile">Profile</TabsTrigger>
            <TabsTrigger value="security">Security</TabsTrigger>
            <TabsTrigger value="sessions">Sessions</TabsTrigger>
            {isOwner && <TabsTrigger value="api">API key</TabsTrigger>}
            {isOwner && <TabsTrigger value="ses">Amazon SES</TabsTrigger>}
          </TabsList>
          <TabsContent value="profile" className="flex flex-col gap-6">
            <ProfileCard me={me} />
          </TabsContent>
          <TabsContent value="security" className="flex flex-col gap-6">
            <TwoFactorCard enabled={me.twoFactorEnabled} />
            <PasswordCard />
          </TabsContent>
          <TabsContent value="sessions" className="flex flex-col gap-6">
            <SessionsCard />
          </TabsContent>
          {isOwner && (
            <TabsContent value="api" className="flex flex-col gap-6">
              <ApiKeyCard apiKey={me.apiKey} />
            </TabsContent>
          )}
          {isOwner && (
            <TabsContent value="ses" className="flex flex-col gap-6">
              <SesCard ses={me.ses} />
              <MaintenanceCard />
            </TabsContent>
          )}
        </Tabs>
      )}
    </PageBody>
  )
}
