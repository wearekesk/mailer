import type { BrandInput, BrandSettingsFieldsFragment } from "@/gql/sdk"

/**
 * `updateBrand` replaces the whole brand config, so every tab starts from
 * the loaded brand and overrides only its own fields. Secrets (SMTP password,
 * captcha secret) are omitted so the stored values are kept, as are the
 * owner-only `allocatedQuota` and `sendMethod`: tabs add them only when the
 * user actually changed them (omitted = keep).
 */
export function toBrandInput(
  brand: BrandSettingsFieldsFragment,
  overrides: Partial<BrandInput> = {}
): BrandInput {
  return {
    name: brand.name,
    fromName: brand.fromName,
    fromEmail: brand.fromEmail,
    replyTo: brand.replyTo,
    queryString: brand.queryString,
    trackOpens: brand.trackOpens,
    trackClicks: brand.trackClicks,
    defaultDoubleOptIn: brand.defaultDoubleOptIn,
    hideListsFromPreferences: brand.hideListsFromPreferences,
    allowedAttachments: brand.allowedAttachments,
    testEmailPrefix: brand.testEmailPrefix,
    gdprOnly: brand.gdprOnly,
    gdprOnlyAutoresponders: brand.gdprOnlyAutoresponders,
    gdprOptions: brand.gdprOptions,
    captchaProvider: brand.captchaProviderSetting,
    captchaSiteKey: brand.captchaSiteKey,
    customDomain: brand.customDomain,
    customDomainProtocol: brand.customDomainProtocol,
    customDomainEnabled: brand.customDomainEnabled,
    smtp: {
      host: brand.smtp.host,
      port: brand.smtp.port,
      security: brand.smtp.security,
      username: brand.smtp.username,
    },
    ...overrides,
  }
}

/** Empty strings from inputs become null. */
export function nullable(value: string | null | undefined): string | null {
  const v = value?.trim()
  return v ? v : null
}
