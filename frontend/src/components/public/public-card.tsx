import type * as React from "react"

import { Avatar, AvatarFallback, AvatarImage } from "@/components/ui/avatar"
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "@/components/ui/card"
import { initials } from "@/lib/format"

export interface PublicBrandLike {
  name: string
  logoUrl?: string | null
}

/** Centered card with the sending brand's logo and name. */
export function PublicCard({
  brand,
  title,
  description,
  children,
  footer,
}: {
  brand?: PublicBrandLike | null
  title: React.ReactNode
  description?: React.ReactNode
  children?: React.ReactNode
  footer?: React.ReactNode
}) {
  return (
    <Card>
      <CardHeader className="items-center text-center">
        {brand && (
          <div className="flex flex-col items-center gap-2 pb-2">
            <Avatar className="size-12 rounded-lg">
              {brand.logoUrl && <AvatarImage src={brand.logoUrl} alt={brand.name} />}
              <AvatarFallback className="rounded-lg">{initials(brand.name)}</AvatarFallback>
            </Avatar>
            <span className="text-sm font-medium text-muted-foreground">{brand.name}</span>
          </div>
        )}
        <CardTitle className="text-xl">{title}</CardTitle>
        {description && <CardDescription>{description}</CardDescription>}
      </CardHeader>
      {children && <CardContent>{children}</CardContent>}
      {footer && <CardFooter className="flex-col gap-2">{footer}</CardFooter>}
    </Card>
  )
}
