/**
 * Authenticated REST downloads/previews served by Rust under `/files`
 * (session-checked). See API_FILES.md.
 */
const enc = encodeURIComponent

export const files = {
  listSubscribersCsv: (listId: string, status?: string) =>
    `/files/lists/${enc(listId)}/subscribers.csv${status ? `?status=${enc(status)}` : ""}`,
  campaignReportCsv: (campaignId: string) => `/files/campaigns/${enc(campaignId)}/report.csv`,
  campaignPreview: (campaignId: string) => `/files/campaigns/${enc(campaignId)}/preview`,
  templatePreview: (templateId: string) => `/files/templates/${enc(templateId)}/preview`,
  aresEmailPreview: (aresEmailId: string) => `/files/autoresponder-emails/${enc(aresEmailId)}/preview`,
  aresEmailReportCsv: (aresEmailId: string) =>
    `/files/autoresponder-emails/${enc(aresEmailId)}/report.csv`,
  segmentMembersCsv: (segmentId: string) => `/files/segments/${enc(segmentId)}/members.csv`,
  formSubmissionsCsv: (formId: string) => `/files/forms/${enc(formId)}/submissions.csv`,
  suppressionCsv: (brandId: string) => `/files/brands/${enc(brandId)}/suppression.csv`,
  blockedDomainsCsv: (brandId: string) => `/files/brands/${enc(brandId)}/blocked-domains.csv`,
  campaignsCsv: (brandId: string) => `/files/brands/${enc(brandId)}/campaigns.csv`,
  importSkippedCsv: (jobId: string) => `/files/imports/${enc(jobId)}/skipped.csv`,
  sampleImportCsv: () => `/files/samples/subscribers.csv`,
}
