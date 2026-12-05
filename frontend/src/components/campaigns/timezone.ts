export function browserTimeZone(): string {
  try {
    return Intl.DateTimeFormat().resolvedOptions().timeZone || "UTC"
  } catch {
    return "UTC"
  }
}

export function allTimeZones(): string[] {
  try {
    return Intl.supportedValuesOf("timeZone")
  } catch {
    return ["UTC"]
  }
}

/** Offset (ms) of `timeZone` from UTC at the given instant. */
function tzOffset(instant: Date, timeZone: string): number {
  const parts = new Intl.DateTimeFormat("en-US", {
    timeZone,
    hourCycle: "h23",
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
  }).formatToParts(instant)
  const get = (t: string) => Number(parts.find((p) => p.type === t)?.value)
  const asUtc = Date.UTC(get("year"), get("month") - 1, get("day"), get("hour"), get("minute"), get("second"))
  return asUtc - instant.getTime()
}

/** Wall-clock date (local Date for y/m/d) + "HH:mm" in `timeZone` → UTC ISO string. */
export function zonedToUtcIso(date: Date, time: string, timeZone: string): string {
  const [h, m] = time.split(":").map(Number)
  const guess = Date.UTC(date.getFullYear(), date.getMonth(), date.getDate(), h || 0, m || 0)
  const first = guess - tzOffset(new Date(guess), timeZone)
  const second = guess - tzOffset(new Date(first), timeZone)
  return new Date(second).toISOString()
}

/** UTC ISO → { date, time } wall-clock parts in `timeZone`. */
export function utcToZoned(iso: string, timeZone: string): { date: Date; time: string } {
  const instant = new Date(iso)
  const shifted = new Date(instant.getTime() + tzOffset(instant, timeZone))
  return {
    date: new Date(shifted.getUTCFullYear(), shifted.getUTCMonth(), shifted.getUTCDate()),
    time: `${String(shifted.getUTCHours()).padStart(2, "0")}:${String(shifted.getUTCMinutes()).padStart(2, "0")}`,
  }
}
