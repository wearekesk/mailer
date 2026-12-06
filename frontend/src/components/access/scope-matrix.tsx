"use client"

import * as React from "react"

import { useAccess } from "@/components/shell/me-context"
import { Button } from "@/components/ui/button"
import { ButtonGroup } from "@/components/ui/button-group"
import { Checkbox } from "@/components/ui/checkbox"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { SCOPE_AREAS, SCOPE_PRESETS, scopeOf, toggleScope, type Scope } from "./scopes"

const LEVELS = [
  { level: "READ", label: "Read" },
  { level: "WRITE", label: "Write" },
  { level: "SEND", label: "Send" },
] as const

/**
 * Areas × Read / Write / Send. Presets fill it in; boxes for scopes the
 * current user doesn't hold are disabled (you can't grant what you lack).
 */
export function ScopeMatrix({
  value,
  onChange,
  idPrefix = "scope",
}: {
  value: Scope[]
  onChange: (scopes: Scope[]) => void
  idPrefix?: string
}) {
  const access = useAccess()
  const grantable = React.useMemo(() => new Set(access.scopes), [access.scopes])
  const selected = new Set(value)

  return (
    <div className="flex flex-col gap-3">
      <ButtonGroup className="flex-wrap" aria-label="Presets">
        {SCOPE_PRESETS.map((preset) => (
          <Button
            key={preset.label}
            type="button"
            variant="outline"
            size="sm"
            onClick={() => onChange(preset.scopes.filter((s) => grantable.has(s)))}
          >
            {preset.label}
          </Button>
        ))}
        <Button type="button" variant="outline" size="sm" onClick={() => onChange([])}>
          Clear
        </Button>
      </ButtonGroup>
      <div className="overflow-hidden rounded-lg border">
        <Table>
          <TableHeader className="bg-muted/50">
            <TableRow>
              <TableHead>Area</TableHead>
              {LEVELS.map((l) => (
                <TableHead key={l.level} className="w-16 text-center">
                  {l.label}
                </TableHead>
              ))}
            </TableRow>
          </TableHeader>
          <TableBody>
            {SCOPE_AREAS.map((area) => (
              <TableRow key={area.key}>
                <TableCell>
                  <div className="flex flex-col">
                    <span className="font-medium">{area.label}</span>
                    <span className="text-xs text-muted-foreground">{area.description}</span>
                  </div>
                </TableCell>
                {LEVELS.map(({ level, label }) => {
                  if (!(area.levels as string[]).includes(level)) return <TableCell key={level} />
                  const scope = scopeOf(area.key, level)
                  const id = `${idPrefix}-${scope}`
                  return (
                    <TableCell key={level} className="text-center">
                      <Checkbox
                        id={id}
                        aria-label={`${area.label}: ${label}`}
                        checked={selected.has(scope)}
                        disabled={!grantable.has(scope)}
                        onCheckedChange={(checked) => onChange(toggleScope(value, scope, !!checked))}
                      />
                    </TableCell>
                  )
                })}
              </TableRow>
            ))}
          </TableBody>
        </Table>
      </div>
    </div>
  )
}
