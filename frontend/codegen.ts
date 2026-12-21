import type { CodegenConfig } from "@graphql-codegen/cli"

const idScalars = [
  "BrandId",
  "ListId",
  "CampaignId",
  "SubscriberId",
  "TemplateId",
  "SegmentId",
  "SegmentConditionId",
  "RuleId",
  "AutoresponderId",
  "AresEmailId",
  "SuppressionId",
  "BlockedDomainId",
  "UserId",
  "SessionId",
  "ImportJobId",
  "MediaAssetId",
  "ContentVersionId",
  "ApiKeyId",
  "LinkId",
  "FormId",
  "FormSubmissionId",
] as const

/**
 * Schema source: live introspection of the running backend
 * (`$BACKEND_URL/graphql`, default http://localhost:8080). Set GRAPHQL_SCHEMA
 * to point at another endpoint or an SDL file.
 */
const schema =
  process.env.GRAPHQL_SCHEMA ??
  `${(process.env.BACKEND_URL ?? "http://localhost:8080").replace(/\/$/, "")}/graphql`

const config: CodegenConfig = {
  schema,
  documents: ["src/graphql/**/*.graphql"],
  generates: {
    "src/gql/sdk.ts": {
      plugins: [
        // Schema types are prefixed: typescript-operations v7 emits the enums and
        // inputs that operations use itself, so unprefixed names would collide.
        { typescript: { typesPrefix: "Schema" } },
        "typescript-operations",
        "typescript-graphql-request",
      ],
      config: {
        documentMode: "string",
        enumsAsTypes: true,
        useTypeImports: true,
        strictScalars: true,
        avoidOptionals: { field: true, inputValue: false, object: true, defaultValue: false },
        maybeValue: "T | null",
        rawRequest: false,
        scalars: {
          ...Object.fromEntries(idScalars.map((s) => [s, "string"])),
          DateTime: "string",
          Date: "string",
          JSON: "unknown",
          Upload: "File",
        },
      },
    },
  },
}

export default config
