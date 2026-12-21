import { type GraphQLClient, type RequestOptions } from 'graphql-request';
export type Maybe<T> = T | null;
export type InputMaybe<T> = T | null;
type GraphQLClientRequestHeaders = RequestOptions['requestHeaders'];
/** All built-in and custom scalars, mapped to their actual values */
export type Scalars = {
  ID: { input: string; output: string; }
  String: { input: string; output: string; }
  Boolean: { input: boolean; output: boolean; }
  Int: { input: number; output: number; }
  Float: { input: number; output: number; }
  ApiKeyId: { input: string; output: string; }
  AresEmailId: { input: string; output: string; }
  AutoresponderId: { input: string; output: string; }
  BlockedDomainId: { input: string; output: string; }
  BrandId: { input: string; output: string; }
  CampaignId: { input: string; output: string; }
  ContentVersionId: { input: string; output: string; }
  Date: { input: string; output: string; }
  DateTime: { input: string; output: string; }
  FormId: { input: string; output: string; }
  FormSubmissionId: { input: string; output: string; }
  ImportJobId: { input: string; output: string; }
  JSON: { input: unknown; output: unknown; }
  LinkId: { input: string; output: string; }
  ListId: { input: string; output: string; }
  MediaAssetId: { input: string; output: string; }
  RuleId: { input: string; output: string; }
  SegmentConditionId: { input: string; output: string; }
  SegmentId: { input: string; output: string; }
  SessionId: { input: string; output: string; }
  SubscriberId: { input: string; output: string; }
  SuppressionId: { input: string; output: string; }
  TemplateId: { input: string; output: string; }
  Upload: { input: File; output: File; }
  UserId: { input: string; output: string; }
};

export type SchemaAddSubscriberInput = {
  customFields?: InputMaybe<Array<SchemaCustomFieldValueInput>>;
  email: Scalars['String']['input'];
  gdprConsent?: InputMaybe<Scalars['Boolean']['input']>;
  name?: InputMaybe<Scalars['String']['input']>;
  notes?: InputMaybe<Scalars['String']['input']>;
};

export type SchemaApiKey = {
  __typename?: 'ApiKey';
  /** Not revoked and not expired. */
  active: Scalars['Boolean']['output'];
  /** Null = every brand the creator can access. */
  brandIds: Maybe<Array<Scalars['BrandId']['output']>>;
  /** Null = every brand the creator can access. */
  brands: Maybe<Array<SchemaBrand>>;
  createdAt: Scalars['DateTime']['output'];
  /** The user the key acts as; it never exceeds their own access. */
  createdBy: Scalars['UserId']['output'];
  expiresAt: Maybe<Scalars['DateTime']['output']>;
  id: Scalars['ApiKeyId']['output'];
  /** Updated at most once a minute. */
  lastUsedAt: Maybe<Scalars['DateTime']['output']>;
  name: Scalars['String']['output'];
  /** First 8 characters of the key (`mlr_xxxx`), for recognising it. */
  prefix: Scalars['String']['output'];
  revokedAt: Maybe<Scalars['DateTime']['output']>;
  scopes: Array<SchemaScope>;
};

export type SchemaApiKeyConnection = {
  __typename?: 'ApiKeyConnection';
  /** A list of edges. */
  edges: Array<SchemaApiKeyEdge>;
  /** A list of nodes. */
  nodes: Array<SchemaApiKey>;
  /** Information to aid in pagination. */
  pageInfo: SchemaPageInfo;
  /** Total number of items across all pages. */
  totalCount: Scalars['Int']['output'];
};

/** An edge in a connection. */
export type SchemaApiKeyEdge = {
  __typename?: 'ApiKeyEdge';
  /** A cursor for use in pagination */
  cursor: Scalars['String']['output'];
  /** The item at the end of the edge */
  node: SchemaApiKey;
};

export type SchemaApiKeyInput = {
  /** Null = every brand you can access (now and later). */
  brandIds?: InputMaybe<Array<Scalars['BrandId']['input']>>;
  /** Null = never expires. */
  expiresAt?: InputMaybe<Scalars['DateTime']['input']>;
  name: Scalars['String']['input'];
  /** At least one; only scopes you hold yourself. */
  scopes: Array<SchemaScope>;
};

export type SchemaAttachment = {
  __typename?: 'Attachment';
  filename: Scalars['String']['output'];
  size: Scalars['Int']['output'];
  /** Authenticated download URL. */
  url: Scalars['String']['output'];
};

export type SchemaAudienceInput = {
  excludedListIds?: InputMaybe<Array<Scalars['ListId']['input']>>;
  excludedSegmentIds?: InputMaybe<Array<Scalars['SegmentId']['input']>>;
  listIds: Array<Scalars['ListId']['input']>;
  segmentIds?: InputMaybe<Array<Scalars['SegmentId']['input']>>;
};

export type SchemaAutoresponder = {
  __typename?: 'Autoresponder';
  customField: Maybe<Scalars['String']['output']>;
  emails: SchemaAutoresponderEmailConnection;
  id: Scalars['AutoresponderId']['output'];
  list: SchemaList;
  name: Scalars['String']['output'];
  type: SchemaAutoresponderType;
};


export type SchemaAutoresponderEmailsArgs = {
  after: InputMaybe<Scalars['String']['input']>;
  before: InputMaybe<Scalars['String']['input']>;
  first: InputMaybe<Scalars['Int']['input']>;
  last: InputMaybe<Scalars['Int']['input']>;
};

export type SchemaAutoresponderConnection = {
  __typename?: 'AutoresponderConnection';
  /** A list of edges. */
  edges: Array<SchemaAutoresponderEdge>;
  /** A list of nodes. */
  nodes: Array<SchemaAutoresponder>;
  /** Information to aid in pagination. */
  pageInfo: SchemaPageInfo;
  /** Total number of items across all pages. */
  totalCount: Scalars['Int']['output'];
};

/** An edge in a connection. */
export type SchemaAutoresponderEdge = {
  __typename?: 'AutoresponderEdge';
  /** A cursor for use in pagination */
  cursor: Scalars['String']['output'];
  /** The item at the end of the edge */
  node: SchemaAutoresponder;
};

export type SchemaAutoresponderEmail = {
  __typename?: 'AutoresponderEmail';
  attachments: Array<SchemaAttachment>;
  autoresponder: SchemaAutoresponder;
  /** 0 = immediately. */
  delayAmount: Scalars['Int']['output'];
  delayUnit: SchemaDelayUnit;
  enabled: Scalars['Boolean']['output'];
  excludedSegments: SchemaSegmentConnection;
  /** Which body parts are sent. */
  format: SchemaEmailFormat;
  fromEmail: Maybe<Scalars['String']['output']>;
  fromName: Maybe<Scalars['String']['output']>;
  html: Maybe<Scalars['String']['output']>;
  id: Scalars['AresEmailId']['output'];
  plainText: Maybe<Scalars['String']['output']>;
  previewUrl: Scalars['String']['output'];
  recipients: Scalars['Int']['output'];
  replyTo: Maybe<Scalars['String']['output']>;
  report: SchemaCampaignReport;
  segments: SchemaSegmentConnection;
  subject: Scalars['String']['output'];
  templateJson: Maybe<Scalars['JSON']['output']>;
  timezone: Maybe<Scalars['String']['output']>;
  trackClicks: Scalars['Boolean']['output'];
  trackOpens: Scalars['Boolean']['output'];
  /** Version history, newest first. */
  versions: SchemaContentVersionConnection;
};


export type SchemaAutoresponderEmailExcludedSegmentsArgs = {
  after: InputMaybe<Scalars['String']['input']>;
  before: InputMaybe<Scalars['String']['input']>;
  first: InputMaybe<Scalars['Int']['input']>;
  last: InputMaybe<Scalars['Int']['input']>;
};


export type SchemaAutoresponderEmailSegmentsArgs = {
  after: InputMaybe<Scalars['String']['input']>;
  before: InputMaybe<Scalars['String']['input']>;
  first: InputMaybe<Scalars['Int']['input']>;
  last: InputMaybe<Scalars['Int']['input']>;
};


export type SchemaAutoresponderEmailVersionsArgs = {
  after: InputMaybe<Scalars['String']['input']>;
  before: InputMaybe<Scalars['String']['input']>;
  first: InputMaybe<Scalars['Int']['input']>;
  last: InputMaybe<Scalars['Int']['input']>;
};

export type SchemaAutoresponderEmailConnection = {
  __typename?: 'AutoresponderEmailConnection';
  /** A list of edges. */
  edges: Array<SchemaAutoresponderEmailEdge>;
  /** A list of nodes. */
  nodes: Array<SchemaAutoresponderEmail>;
  /** Information to aid in pagination. */
  pageInfo: SchemaPageInfo;
  /** Total number of items across all pages. */
  totalCount: Scalars['Int']['output'];
};

/** An edge in a connection. */
export type SchemaAutoresponderEmailEdge = {
  __typename?: 'AutoresponderEmailEdge';
  /** A cursor for use in pagination */
  cursor: Scalars['String']['output'];
  /** The item at the end of the edge */
  node: SchemaAutoresponderEmail;
};

export type SchemaAutoresponderEmailInput = {
  content?: InputMaybe<SchemaEmailContentInput>;
  delayAmount: Scalars['Int']['input'];
  delayUnit: SchemaDelayUnit;
  excludedSegmentIds?: InputMaybe<Array<Scalars['SegmentId']['input']>>;
  fromEmail?: InputMaybe<Scalars['String']['input']>;
  fromName?: InputMaybe<Scalars['String']['input']>;
  replyTo?: InputMaybe<Scalars['String']['input']>;
  segmentIds?: InputMaybe<Array<Scalars['SegmentId']['input']>>;
  subject: Scalars['String']['input'];
  timezone?: InputMaybe<Scalars['String']['input']>;
  trackClicks: Scalars['Boolean']['input'];
  trackOpens: Scalars['Boolean']['input'];
};

export type SchemaAutoresponderType =
  /** Sent relative to a DATE custom field (e.g. birthday). */
  | 'CUSTOM_FIELD_DATE'
  /** Sent relative to the subscribe date. */
  | 'SIGNUP';

export type SchemaBlockedDomain = {
  __typename?: 'BlockedDomain';
  blockAttempts: Scalars['Int']['output'];
  createdAt: Maybe<Scalars['DateTime']['output']>;
  domain: Scalars['String']['output'];
  id: Scalars['BlockedDomainId']['output'];
};

export type SchemaBlockedDomainConnection = {
  __typename?: 'BlockedDomainConnection';
  /** A list of edges. */
  edges: Array<SchemaBlockedDomainEdge>;
  /** A list of nodes. */
  nodes: Array<SchemaBlockedDomain>;
  /** Information to aid in pagination. */
  pageInfo: SchemaPageInfo;
  /** Total number of items across all pages. */
  totalCount: Scalars['Int']['output'];
};

/** An edge in a connection. */
export type SchemaBlockedDomainEdge = {
  __typename?: 'BlockedDomainEdge';
  /** A cursor for use in pagination */
  cursor: Scalars['String']['output'];
  /** The item at the end of the edge */
  node: SchemaBlockedDomain;
};

export type SchemaBounceKind =
  | 'HARD'
  | 'SOFT';

export type SchemaBrand = {
  __typename?: 'Brand';
  allowedAttachments: Maybe<Scalars['String']['output']>;
  autoresponders: SchemaAutoresponderConnection;
  blockedDomains: SchemaBlockedDomainConnection;
  campaigns: SchemaCampaignConnection;
  /** Signup captcha in effect (NONE unless both keys are set). */
  captchaProvider: SchemaCaptchaProvider;
  /** The provider chosen in settings, even if keys are still missing. */
  captchaProviderSetting: SchemaCaptchaProvider;
  /** Never returned; true when stored. */
  captchaSecretSet: Scalars['Boolean']['output'];
  captchaSiteKey: Maybe<Scalars['String']['output']>;
  customDomain: Maybe<Scalars['String']['output']>;
  customDomainEnabled: Scalars['Boolean']['output'];
  customDomainProtocol: Maybe<Scalars['String']['output']>;
  dashboard: SchemaBrandDashboard;
  /** New lists default to double opt-in. */
  defaultDoubleOptIn: Scalars['Boolean']['output'];
  /** The brand's forms, by name (`forms:read`). */
  forms: SchemaFormConnection;
  fromEmail: Maybe<Scalars['String']['output']>;
  fromName: Maybe<Scalars['String']['output']>;
  gdprOnly: Scalars['Boolean']['output'];
  gdprOnlyAutoresponders: Scalars['Boolean']['output'];
  gdprOptions: Scalars['Boolean']['output'];
  hideListsFromPreferences: Scalars['Boolean']['output'];
  id: Scalars['BrandId']['output'];
  lists: SchemaListConnection;
  logoUrl: Maybe<Scalars['String']['output']>;
  media: SchemaMediaAssetConnection;
  name: Scalars['String']['output'];
  /**
   * Liquid tag presets for the editor (built-ins only; use
   * `List.personalization` for a list's fields and segments).
   */
  personalization: SchemaPersonalization;
  /** Default UTM query string appended to links. */
  queryString: Maybe<Scalars['String']['output']>;
  quota: SchemaBrandQuota;
  replyTo: Maybe<Scalars['String']['output']>;
  rules: SchemaRuleConnection;
  segments: SchemaSegmentConnection;
  sendMethod: SchemaSendMethod;
  /**
   * SES configuration set used for event publishing (set by
   * `setupSesEvents`).
   */
  sesConfigurationSet: Maybe<Scalars['String']['output']>;
  sesIdentityStatus: SchemaSesIdentityStatus;
  /** Live status of the SES event publishing setup (calls AWS). */
  sesSetupStatus: SchemaSesSetupStatus;
  smtp: SchemaSmtpSettings;
  stats: SchemaBrandStats;
  /** Emails subscribed to more than one list in this brand. */
  subscriberConflicts: SchemaSubscriberConflictConnection;
  suppressions: SchemaSuppressionConnection;
  team: SchemaTeamMemberConnection;
  templates: SchemaTemplateConnection;
  testEmailPrefix: Maybe<Scalars['String']['output']>;
  trackClicks: Scalars['Boolean']['output'];
  trackOpens: Scalars['Boolean']['output'];
};


export type SchemaBrandAutorespondersArgs = {
  after: InputMaybe<Scalars['String']['input']>;
  before: InputMaybe<Scalars['String']['input']>;
  first: InputMaybe<Scalars['Int']['input']>;
  last: InputMaybe<Scalars['Int']['input']>;
};


export type SchemaBrandBlockedDomainsArgs = {
  after: InputMaybe<Scalars['String']['input']>;
  before: InputMaybe<Scalars['String']['input']>;
  first: InputMaybe<Scalars['Int']['input']>;
  last: InputMaybe<Scalars['Int']['input']>;
  search: InputMaybe<Scalars['String']['input']>;
};


export type SchemaBrandCampaignsArgs = {
  after: InputMaybe<Scalars['String']['input']>;
  before: InputMaybe<Scalars['String']['input']>;
  first: InputMaybe<Scalars['Int']['input']>;
  last: InputMaybe<Scalars['Int']['input']>;
  search: InputMaybe<Scalars['String']['input']>;
  status: InputMaybe<SchemaCampaignStatus>;
};


export type SchemaBrandDashboardArgs = {
  days?: InputMaybe<Scalars['Int']['input']>;
};


export type SchemaBrandFormsArgs = {
  after: InputMaybe<Scalars['String']['input']>;
  before: InputMaybe<Scalars['String']['input']>;
  first: InputMaybe<Scalars['Int']['input']>;
  last: InputMaybe<Scalars['Int']['input']>;
};


export type SchemaBrandListsArgs = {
  after: InputMaybe<Scalars['String']['input']>;
  before: InputMaybe<Scalars['String']['input']>;
  first: InputMaybe<Scalars['Int']['input']>;
  includeHidden?: InputMaybe<Scalars['Boolean']['input']>;
  last: InputMaybe<Scalars['Int']['input']>;
  search: InputMaybe<Scalars['String']['input']>;
};


export type SchemaBrandMediaArgs = {
  after: InputMaybe<Scalars['String']['input']>;
  before: InputMaybe<Scalars['String']['input']>;
  first: InputMaybe<Scalars['Int']['input']>;
  last: InputMaybe<Scalars['Int']['input']>;
  search: InputMaybe<Scalars['String']['input']>;
};


export type SchemaBrandRulesArgs = {
  after: InputMaybe<Scalars['String']['input']>;
  before: InputMaybe<Scalars['String']['input']>;
  first: InputMaybe<Scalars['Int']['input']>;
  last: InputMaybe<Scalars['Int']['input']>;
};


export type SchemaBrandSegmentsArgs = {
  after: InputMaybe<Scalars['String']['input']>;
  before: InputMaybe<Scalars['String']['input']>;
  first: InputMaybe<Scalars['Int']['input']>;
  last: InputMaybe<Scalars['Int']['input']>;
};


export type SchemaBrandSubscriberConflictsArgs = {
  after: InputMaybe<Scalars['String']['input']>;
  before: InputMaybe<Scalars['String']['input']>;
  first: InputMaybe<Scalars['Int']['input']>;
  last: InputMaybe<Scalars['Int']['input']>;
};


export type SchemaBrandSuppressionsArgs = {
  after: InputMaybe<Scalars['String']['input']>;
  before: InputMaybe<Scalars['String']['input']>;
  first: InputMaybe<Scalars['Int']['input']>;
  last: InputMaybe<Scalars['Int']['input']>;
  search: InputMaybe<Scalars['String']['input']>;
};


export type SchemaBrandTeamArgs = {
  after: InputMaybe<Scalars['String']['input']>;
  before: InputMaybe<Scalars['String']['input']>;
  first: InputMaybe<Scalars['Int']['input']>;
  last: InputMaybe<Scalars['Int']['input']>;
};


export type SchemaBrandTemplatesArgs = {
  after: InputMaybe<Scalars['String']['input']>;
  before: InputMaybe<Scalars['String']['input']>;
  first: InputMaybe<Scalars['Int']['input']>;
  last: InputMaybe<Scalars['Int']['input']>;
  search: InputMaybe<Scalars['String']['input']>;
};

export type SchemaBrandConnection = {
  __typename?: 'BrandConnection';
  /** A list of edges. */
  edges: Array<SchemaBrandEdge>;
  /** A list of nodes. */
  nodes: Array<SchemaBrand>;
  /** Information to aid in pagination. */
  pageInfo: SchemaPageInfo;
  /** Total number of items across all pages. */
  totalCount: Scalars['Int']['output'];
};

export type SchemaBrandDashboard = {
  __typename?: 'BrandDashboard';
  /** 0..1 */
  avgClickRate: Scalars['Float']['output'];
  /** 0..1 */
  avgOpenRate: Scalars['Float']['output'];
  campaignsSent: Scalars['Int']['output'];
  recipients: Scalars['Int']['output'];
  series: Array<SchemaDailyStat>;
  /** Net change in active subscribers over the window. */
  subscriberDelta: Scalars['Int']['output'];
  totalSubscribers: Scalars['Int']['output'];
};

/** An edge in a connection. */
export type SchemaBrandEdge = {
  __typename?: 'BrandEdge';
  /** A cursor for use in pagination */
  cursor: Scalars['String']['output'];
  /** The item at the end of the edge */
  node: SchemaBrand;
};

export type SchemaBrandInput = {
  /**
   * Monthly quota. Omit to keep the stored value (unlimited for new
   * brands); null or -1 = unlimited. Changing it needs the account owner.
   */
  allocatedQuota?: InputMaybe<Scalars['Int']['input']>;
  allowedAttachments?: InputMaybe<Scalars['String']['input']>;
  /** Signup captcha provider; omit to keep the current one. */
  captchaProvider?: InputMaybe<SchemaCaptchaProvider>;
  /** Secret key for the selected provider. Omit to keep; "" clears. */
  captchaSecretKey?: InputMaybe<Scalars['String']['input']>;
  /** Site key for the selected captcha provider. */
  captchaSiteKey?: InputMaybe<Scalars['String']['input']>;
  customDomain?: InputMaybe<Scalars['String']['input']>;
  customDomainEnabled?: InputMaybe<Scalars['Boolean']['input']>;
  customDomainProtocol?: InputMaybe<Scalars['String']['input']>;
  defaultDoubleOptIn?: InputMaybe<Scalars['Boolean']['input']>;
  fromEmail?: InputMaybe<Scalars['String']['input']>;
  fromName?: InputMaybe<Scalars['String']['input']>;
  gdprOnly?: InputMaybe<Scalars['Boolean']['input']>;
  gdprOnlyAutoresponders?: InputMaybe<Scalars['Boolean']['input']>;
  gdprOptions?: InputMaybe<Scalars['Boolean']['input']>;
  hideListsFromPreferences?: InputMaybe<Scalars['Boolean']['input']>;
  name: Scalars['String']['input'];
  queryString?: InputMaybe<Scalars['String']['input']>;
  replyTo?: InputMaybe<Scalars['String']['input']>;
  /**
   * Omit to keep the stored method (SMTP for new brands). Changing it
   * needs the account owner.
   */
  sendMethod?: InputMaybe<SchemaSendMethod>;
  smtp?: InputMaybe<SchemaSmtpInput>;
  testEmailPrefix?: InputMaybe<Scalars['String']['input']>;
  trackClicks?: InputMaybe<Scalars['Boolean']['input']>;
  trackOpens?: InputMaybe<Scalars['Boolean']['input']>;
};

export type SchemaBrandQuota = {
  __typename?: 'BrandQuota';
  /** Null = unlimited. */
  allocated: Maybe<Scalars['Int']['output']>;
  nextResetAt: Maybe<Scalars['DateTime']['output']>;
  /** Day of month the quota resets. */
  resetDay: Maybe<Scalars['Int']['output']>;
  used: Scalars['Int']['output'];
};

export type SchemaBrandStats = {
  __typename?: 'BrandStats';
  campaignCount: Scalars['Int']['output'];
  listCount: Scalars['Int']['output'];
  /** Recipients delivered in the last 30 days. */
  sentLast30Days: Scalars['Int']['output'];
  subscriberCount: Scalars['Int']['output'];
};

/** Result of a bulk operation. */
export type SchemaBulkResult = {
  __typename?: 'BulkResult';
  /** Number of rows added, changed or removed. */
  affected: Scalars['Int']['output'];
};

export type SchemaBulkSubscriberAction =
  | 'DELETE'
  | 'RESUBSCRIBE'
  | 'UNSUBSCRIBE';

export type SchemaCampaign = {
  __typename?: 'Campaign';
  attachments: Array<SchemaAttachment>;
  audience: SchemaCampaignAudience;
  brand: SchemaBrand;
  createdAt: Maybe<Scalars['DateTime']['output']>;
  /** Which body parts are sent. */
  format: SchemaEmailFormat;
  fromEmail: Scalars['String']['output'];
  fromName: Scalars['String']['output'];
  html: Maybe<Scalars['String']['output']>;
  id: Scalars['CampaignId']['output'];
  /** Broken-link checks were dismissed by the user. */
  ignoreLinkChecks: Scalars['Boolean']['output'];
  label: Maybe<Scalars['String']['output']>;
  plainText: Maybe<Scalars['String']['output']>;
  /** GET /files/campaigns/{id}/preview */
  previewUrl: Scalars['String']['output'];
  queryString: Maybe<Scalars['String']['output']>;
  /** Delivered so far. */
  recipients: Scalars['Int']['output'];
  replyTo: Scalars['String']['output'];
  report: SchemaCampaignReport;
  scheduledAt: Maybe<Scalars['DateTime']['output']>;
  sentAt: Maybe<Scalars['DateTime']['output']>;
  stats: SchemaCampaignStats;
  status: SchemaCampaignStatus;
  subject: Scalars['String']['output'];
  templateJson: Maybe<Scalars['JSON']['output']>;
  timezone: Maybe<Scalars['String']['output']>;
  /** Internal name. */
  title: Scalars['String']['output'];
  /** Total target. */
  toSend: Scalars['Int']['output'];
  trackClicks: Scalars['Boolean']['output'];
  trackOpens: Scalars['Boolean']['output'];
  /** Version history, newest first. */
  versions: SchemaContentVersionConnection;
  /** Public "view in browser" URL (generic recipient), once sending started. */
  webVersionUrl: Maybe<Scalars['String']['output']>;
};


export type SchemaCampaignVersionsArgs = {
  after: InputMaybe<Scalars['String']['input']>;
  before: InputMaybe<Scalars['String']['input']>;
  first: InputMaybe<Scalars['Int']['input']>;
  last: InputMaybe<Scalars['Int']['input']>;
};

export type SchemaCampaignAudience = {
  __typename?: 'CampaignAudience';
  excludedLists: SchemaListConnection;
  excludedSegments: SchemaSegmentConnection;
  lists: SchemaListConnection;
  segments: SchemaSegmentConnection;
};


export type SchemaCampaignAudienceExcludedListsArgs = {
  after: InputMaybe<Scalars['String']['input']>;
  before: InputMaybe<Scalars['String']['input']>;
  first: InputMaybe<Scalars['Int']['input']>;
  last: InputMaybe<Scalars['Int']['input']>;
};


export type SchemaCampaignAudienceExcludedSegmentsArgs = {
  after: InputMaybe<Scalars['String']['input']>;
  before: InputMaybe<Scalars['String']['input']>;
  first: InputMaybe<Scalars['Int']['input']>;
  last: InputMaybe<Scalars['Int']['input']>;
};


export type SchemaCampaignAudienceListsArgs = {
  after: InputMaybe<Scalars['String']['input']>;
  before: InputMaybe<Scalars['String']['input']>;
  first: InputMaybe<Scalars['Int']['input']>;
  last: InputMaybe<Scalars['Int']['input']>;
};


export type SchemaCampaignAudienceSegmentsArgs = {
  after: InputMaybe<Scalars['String']['input']>;
  before: InputMaybe<Scalars['String']['input']>;
  first: InputMaybe<Scalars['Int']['input']>;
  last: InputMaybe<Scalars['Int']['input']>;
};

export type SchemaCampaignConnection = {
  __typename?: 'CampaignConnection';
  /** A list of edges. */
  edges: Array<SchemaCampaignEdge>;
  /** A list of nodes. */
  nodes: Array<SchemaCampaign>;
  /** Information to aid in pagination. */
  pageInfo: SchemaPageInfo;
  /** Total number of items across all pages. */
  totalCount: Scalars['Int']['output'];
};

/** An edge in a connection. */
export type SchemaCampaignEdge = {
  __typename?: 'CampaignEdge';
  /** A cursor for use in pagination */
  cursor: Scalars['String']['output'];
  /** The item at the end of the edge */
  node: SchemaCampaign;
};

export type SchemaCampaignProgress = {
  __typename?: 'CampaignProgress';
  campaignId: Scalars['CampaignId']['output'];
  errors: Scalars['Int']['output'];
  /** 0..1 */
  progress: Scalars['Float']['output'];
  recipients: Scalars['Int']['output'];
  status: SchemaCampaignStatus;
  toSend: Scalars['Int']['output'];
};

export type SchemaCampaignReport = {
  __typename?: 'CampaignReport';
  bounceRate: Scalars['Float']['output'];
  bounced: Scalars['Int']['output'];
  bouncedHard: Scalars['Int']['output'];
  /** Recipients whose message bounced (attributed to this email). */
  bouncedRecipients: SchemaDeliveryRecipientConnection;
  bouncedSoft: Scalars['Int']['output'];
  bouncedSubscribers: SchemaRecipientActivityConnection;
  clickRate: Scalars['Float']['output'];
  clickToOpenRate: Scalars['Float']['output'];
  /** Subscribers who clicked (optionally one link), by first click. */
  clicked: SchemaRecipientEngagementConnection;
  clients: Array<SchemaClientCount>;
  complained: Scalars['Int']['output'];
  /** Recipients who complained about this email. */
  complainedRecipients: SchemaDeliveryRecipientConnection;
  complainedSubscribers: SchemaRecipientActivityConnection;
  complaintRate: Scalars['Float']['output'];
  /** Delivered (SES delivery events when available, else sent − bounced). */
  delivered: Scalars['Int']['output'];
  /** Delivered recipients (SES delivery events; includes complainers). */
  deliveredRecipients: SchemaDeliveryRecipientConnection;
  deliveryRate: Scalars['Float']['output'];
  /** Whether delivered/bounced/complained come from provider events. */
  deliveryTracked: Scalars['Boolean']['output'];
  devices: Array<SchemaDeviceCount>;
  fromEmail: Maybe<Scalars['String']['output']>;
  fromName: Maybe<Scalars['String']['output']>;
  /**
   * Attribution to show with location data (required by the DB-IP Lite
   * license); null when no GeoIP database is loaded.
   */
  geoAttribution: Maybe<Scalars['String']['output']>;
  /** Every tracked link with human click counts, most clicked first. */
  links: SchemaReportLinkConnection;
  /** Audience lists (the autoresponder's list for autoresponder emails). */
  lists: Array<SchemaReportAudienceList>;
  /** Clicks flagged as bots / link scanners. */
  machineClicks: Scalars['Int']['output'];
  /**
   * Opens flagged as bots or Apple Mail Privacy Protection (excluded
   * from every other open number).
   */
  machineOpens: Scalars['Int']['output'];
  openRate: Scalars['Float']['output'];
  /** Subscribers who opened, by first open. */
  opened: SchemaRecipientEngagementConnection;
  /**
   * False for plain-text emails: there is no tracking pixel, so open and
   * click-to-open rates are not meaningful.
   */
  opensTracked: Scalars['Boolean']['output'];
  recipients: Scalars['Int']['output'];
  /** Rejected by the provider (SES Reject / Rendering Failure). */
  rejected: Scalars['Int']['output'];
  /** Campaign health score, 0–100 (see `scoreBreakdown`). */
  score: Scalars['Int']['output'];
  scoreBreakdown: Array<SchemaScoreFactor>;
  segments: Array<SchemaReportAudienceSegment>;
  /** Messages handed to the provider. */
  sent: Scalars['Int']['output'];
  /** Null for autoresponder emails (sent continuously). */
  sentAt: Maybe<Scalars['DateTime']['output']>;
  subject: Scalars['String']['output'];
  timeline: Array<SchemaTimelinePoint>;
  title: Scalars['String']['output'];
  toSend: Scalars['Int']['output'];
  /** Cities of human openers/clickers. */
  topCities: Array<SchemaLocationCount>;
  /**
   * Countries of subscribers with a human open or click (from the client
   * IP at the time of the event).
   */
  topCountries: Array<SchemaCountryCount>;
  topLinks: Array<SchemaLinkClicks>;
  /** Regions (state/province) of human openers/clickers. */
  topRegions: Array<SchemaLocationCount>;
  totalClicks: Scalars['Int']['output'];
  totalOpens: Scalars['Int']['output'];
  uniqueClickers: Scalars['Int']['output'];
  /** Unique human clickers (same as `uniqueClickers`). */
  uniqueClicks: Scalars['Int']['output'];
  uniqueOpens: Scalars['Int']['output'];
  /** Delivered − unique human opens. */
  unopened: Scalars['Int']['output'];
  unsubscribeRate: Scalars['Float']['output'];
  unsubscribed: Scalars['Int']['output'];
  unsubscribedSubscribers: SchemaRecipientActivityConnection;
};


export type SchemaCampaignReportBouncedRecipientsArgs = {
  after: InputMaybe<Scalars['String']['input']>;
  before: InputMaybe<Scalars['String']['input']>;
  first: InputMaybe<Scalars['Int']['input']>;
  last: InputMaybe<Scalars['Int']['input']>;
};


export type SchemaCampaignReportBouncedSubscribersArgs = {
  after: InputMaybe<Scalars['String']['input']>;
  before: InputMaybe<Scalars['String']['input']>;
  first: InputMaybe<Scalars['Int']['input']>;
  last: InputMaybe<Scalars['Int']['input']>;
};


export type SchemaCampaignReportClickedArgs = {
  after: InputMaybe<Scalars['String']['input']>;
  before: InputMaybe<Scalars['String']['input']>;
  first: InputMaybe<Scalars['Int']['input']>;
  includeMachine?: Scalars['Boolean']['input'];
  last: InputMaybe<Scalars['Int']['input']>;
  linkId: InputMaybe<Scalars['LinkId']['input']>;
};


export type SchemaCampaignReportComplainedRecipientsArgs = {
  after: InputMaybe<Scalars['String']['input']>;
  before: InputMaybe<Scalars['String']['input']>;
  first: InputMaybe<Scalars['Int']['input']>;
  last: InputMaybe<Scalars['Int']['input']>;
};


export type SchemaCampaignReportComplainedSubscribersArgs = {
  after: InputMaybe<Scalars['String']['input']>;
  before: InputMaybe<Scalars['String']['input']>;
  first: InputMaybe<Scalars['Int']['input']>;
  last: InputMaybe<Scalars['Int']['input']>;
};


export type SchemaCampaignReportDeliveredRecipientsArgs = {
  after: InputMaybe<Scalars['String']['input']>;
  before: InputMaybe<Scalars['String']['input']>;
  first: InputMaybe<Scalars['Int']['input']>;
  last: InputMaybe<Scalars['Int']['input']>;
};


export type SchemaCampaignReportLinksArgs = {
  after: InputMaybe<Scalars['String']['input']>;
  before: InputMaybe<Scalars['String']['input']>;
  first: InputMaybe<Scalars['Int']['input']>;
  last: InputMaybe<Scalars['Int']['input']>;
};


export type SchemaCampaignReportOpenedArgs = {
  after: InputMaybe<Scalars['String']['input']>;
  before: InputMaybe<Scalars['String']['input']>;
  first: InputMaybe<Scalars['Int']['input']>;
  includeMachine?: Scalars['Boolean']['input'];
  last: InputMaybe<Scalars['Int']['input']>;
};


export type SchemaCampaignReportTimelineArgs = {
  bucket?: InputMaybe<SchemaTimelineBucket>;
};


export type SchemaCampaignReportTopCitiesArgs = {
  first?: InputMaybe<Scalars['Int']['input']>;
};


export type SchemaCampaignReportTopCountriesArgs = {
  first?: InputMaybe<Scalars['Int']['input']>;
};


export type SchemaCampaignReportTopLinksArgs = {
  first?: InputMaybe<Scalars['Int']['input']>;
};


export type SchemaCampaignReportTopRegionsArgs = {
  first?: InputMaybe<Scalars['Int']['input']>;
};


export type SchemaCampaignReportUnsubscribedSubscribersArgs = {
  after: InputMaybe<Scalars['String']['input']>;
  before: InputMaybe<Scalars['String']['input']>;
  first: InputMaybe<Scalars['Int']['input']>;
  last: InputMaybe<Scalars['Int']['input']>;
};

export type SchemaCampaignStats = {
  __typename?: 'CampaignStats';
  bounced: Scalars['Int']['output'];
  /** 0..1 */
  clickRate: Scalars['Float']['output'];
  complained: Scalars['Int']['output'];
  /** 0..1 */
  openRate: Scalars['Float']['output'];
  /** False for plain-text campaigns (no tracking pixel). */
  opensTracked: Scalars['Boolean']['output'];
  recipients: Scalars['Int']['output'];
  uniqueClicks: Scalars['Int']['output'];
  uniqueOpens: Scalars['Int']['output'];
  unsubscribed: Scalars['Int']['output'];
};

export type SchemaCampaignStatus =
  | 'DRAFT'
  | 'SCHEDULED'
  | 'SENDING'
  | 'SENT'
  | 'STOPPED';

/** Signup-form spam protection. */
export type SchemaCaptchaProvider =
  /** No captcha (honeypot + rate limiting only). */
  | 'NONE'
  /** Google reCAPTCHA v2 (checkbox). */
  | 'RECAPTCHA'
  /** Cloudflare Turnstile. */
  | 'TURNSTILE';

export type SchemaChangePasswordInput = {
  currentPassword: Scalars['String']['input'];
  newPassword: Scalars['String']['input'];
};

export type SchemaClientCount = {
  __typename?: 'ClientCount';
  count: Scalars['Int']['output'];
  /** Mail client or browser (`Apple Mail`, `Gmail`, `Outlook`, `Chrome`, …). */
  name: Scalars['String']['output'];
};

export type SchemaConditionComparison =
  | 'CONTAINS'
  | 'ENDS_WITH'
  | 'GREATER_THAN'
  | 'IS'
  | 'IS_EMPTY'
  | 'IS_NOT'
  | 'IS_NOT_EMPTY'
  | 'LESS_THAN'
  | 'NOT_CONTAINS'
  | 'STARTS_WITH';

export type SchemaConfirmResult = {
  __typename?: 'ConfirmResult';
  brand: Maybe<SchemaPublicBrand>;
  listName: Maybe<Scalars['String']['output']>;
  ok: Scalars['Boolean']['output'];
  redirectUrl: Maybe<Scalars['String']['output']>;
};

export type SchemaContentOwnerKind =
  | 'ARES_EMAIL'
  | 'CAMPAIGN'
  | 'TEMPLATE';

export type SchemaContentVersion = {
  __typename?: 'ContentVersion';
  author: Maybe<SchemaContentVersionAuthor>;
  /** Templatical `TemplateContent` (null for legacy HTML-only content). */
  content: Maybe<Scalars['JSON']['output']>;
  createdAt: Scalars['DateTime']['output'];
  /** Body format at the time (`BOTH` for versions from before formats). */
  format: SchemaEmailFormat;
  html: Maybe<Scalars['String']['output']>;
  id: Scalars['ContentVersionId']['output'];
  /** Recorded by a content save (`true`) rather than asked for. */
  isAutomatic: Scalars['Boolean']['output'];
  label: Maybe<Scalars['String']['output']>;
  ownerKind: SchemaContentOwnerKind;
  plainText: Maybe<Scalars['String']['output']>;
  /** Subject at the time (campaigns and autoresponder emails). */
  subject: Maybe<Scalars['String']['output']>;
};

export type SchemaContentVersionAuthor = {
  __typename?: 'ContentVersionAuthor';
  id: Scalars['UserId']['output'];
  name: Maybe<Scalars['String']['output']>;
};

export type SchemaContentVersionConnection = {
  __typename?: 'ContentVersionConnection';
  /** A list of edges. */
  edges: Array<SchemaContentVersionEdge>;
  /** A list of nodes. */
  nodes: Array<SchemaContentVersion>;
  /** Information to aid in pagination. */
  pageInfo: SchemaPageInfo;
  /** Total number of items across all pages. */
  totalCount: Scalars['Int']['output'];
};

/** An edge in a connection. */
export type SchemaContentVersionEdge = {
  __typename?: 'ContentVersionEdge';
  /** A cursor for use in pagination */
  cursor: Scalars['String']['output'];
  /** The item at the end of the edge */
  node: SchemaContentVersion;
};

export type SchemaCountryCount = {
  __typename?: 'CountryCount';
  /** Unique subscribers (human opens/clicks for reports). */
  count: Scalars['Int']['output'];
  /** ISO 3166-1 alpha-2, or `??` when unknown. */
  country: Scalars['String']['output'];
};

export type SchemaCreateAutoresponderInput = {
  customField?: InputMaybe<Scalars['String']['input']>;
  listId: Scalars['ListId']['input'];
  name: Scalars['String']['input'];
  type: SchemaAutoresponderType;
};

export type SchemaCreateCampaignInput = {
  fromEmail: Scalars['String']['input'];
  fromName: Scalars['String']['input'];
  label?: InputMaybe<Scalars['String']['input']>;
  replyTo: Scalars['String']['input'];
  subject: Scalars['String']['input'];
  /** Start from a template's content. */
  templateId?: InputMaybe<Scalars['TemplateId']['input']>;
  title: Scalars['String']['input'];
};

/** Exactly one owner id. */
export type SchemaCreateContentVersionInput = {
  aresEmailId?: InputMaybe<Scalars['AresEmailId']['input']>;
  campaignId?: InputMaybe<Scalars['CampaignId']['input']>;
  /** Name of the checkpoint (≤ 200 characters). */
  label?: InputMaybe<Scalars['String']['input']>;
  templateId?: InputMaybe<Scalars['TemplateId']['input']>;
};

export type SchemaCreateListInput = {
  doubleOptIn?: InputMaybe<Scalars['Boolean']['input']>;
  name: Scalars['String']['input'];
};

export type SchemaCreateSegmentInput = {
  listId: Scalars['ListId']['input'];
  name: Scalars['String']['input'];
};

export type SchemaCreateTemplateInput = {
  content?: InputMaybe<SchemaEmailContentInput>;
  name: Scalars['String']['input'];
};

/** Result of `createApiKey`. */
export type SchemaCreatedApiKey = {
  __typename?: 'CreatedApiKey';
  apiKey: SchemaApiKey;
  /** The raw key (`mlr_…`). Shown only now; store it safely. */
  key: Scalars['String']['output'];
};

export type SchemaCustomField = {
  __typename?: 'CustomField';
  name: Scalars['String']['output'];
  type: SchemaCustomFieldType;
};

export type SchemaCustomFieldType =
  | 'DATE'
  | 'TEXT';

export type SchemaCustomFieldValue = {
  __typename?: 'CustomFieldValue';
  name: Scalars['String']['output'];
  type: SchemaCustomFieldType;
  /** Raw value; DATE fields are ISO dates (YYYY-MM-DD). */
  value: Maybe<Scalars['String']['output']>;
};

export type SchemaCustomFieldValueInput = {
  name: Scalars['String']['input'];
  value?: InputMaybe<Scalars['String']['input']>;
};

export type SchemaDailyStat = {
  __typename?: 'DailyStat';
  clicks: Scalars['Int']['output'];
  date: Scalars['Date']['output'];
  opens: Scalars['Int']['output'];
  sent: Scalars['Int']['output'];
  subscribed: Scalars['Int']['output'];
  unsubscribed: Scalars['Int']['output'];
};

export type SchemaDelayUnit =
  | 'DAYS'
  | 'HOURS'
  | 'MINUTES'
  | 'MONTHS'
  | 'WEEKS';

/** A recipient by delivery status (from SES events). */
export type SchemaDeliveryRecipient = {
  __typename?: 'DeliveryRecipient';
  /** Time of the latest status change. */
  at: Maybe<Scalars['DateTime']['output']>;
  bounceType: Maybe<SchemaBounceKind>;
  /** Provider diagnostic (SMTP response, bounce reason, feedback type). */
  detail: Maybe<Scalars['String']['output']>;
  email: Scalars['String']['output'];
  name: Maybe<Scalars['String']['output']>;
  subscriberId: Scalars['SubscriberId']['output'];
};

export type SchemaDeliveryRecipientConnection = {
  __typename?: 'DeliveryRecipientConnection';
  /** A list of edges. */
  edges: Array<SchemaDeliveryRecipientEdge>;
  /** A list of nodes. */
  nodes: Array<SchemaDeliveryRecipient>;
  /** Information to aid in pagination. */
  pageInfo: SchemaPageInfo;
  /** Total number of items across all pages. */
  totalCount: Scalars['Int']['output'];
};

/** An edge in a connection. */
export type SchemaDeliveryRecipientEdge = {
  __typename?: 'DeliveryRecipientEdge';
  /** A cursor for use in pagination */
  cursor: Scalars['String']['output'];
  /** The item at the end of the edge */
  node: SchemaDeliveryRecipient;
};

export type SchemaDeviceCount = {
  __typename?: 'DeviceCount';
  /** Unique human openers/clickers seen on this device kind. */
  count: Scalars['Int']['output'];
  kind: SchemaDeviceKind;
};

export type SchemaDeviceKind =
  | 'DESKTOP'
  | 'MOBILE'
  | 'TABLET'
  | 'UNKNOWN';

/** A display condition (Templatical `DisplayCondition`). */
export type SchemaDisplayConditionDef = {
  __typename?: 'DisplayConditionDef';
  after: Scalars['String']['output'];
  before: Scalars['String']['output'];
  description: Maybe<Scalars['String']['output']>;
  group: Maybe<Scalars['String']['output']>;
  label: Scalars['String']['output'];
};

/** Email body as stored by the Templatical editor: JSON + compiled HTML. */
export type SchemaEmailContentInput = {
  /** Defaults to `BOTH`. */
  format?: SchemaEmailFormat;
  /**
   * Compiled, sendable HTML. May be empty for `PLAIN` (the stored design
   * is kept).
   */
  html?: Scalars['String']['input'];
  /** Text body. Null/empty under `BOTH` generates it from the HTML. */
  plainText?: InputMaybe<Scalars['String']['input']>;
  /** Templatical TemplateContent JSON. Null for legacy HTML-only content. */
  templateJson?: InputMaybe<Scalars['JSON']['input']>;
};

/** Which body parts an email is sent with. */
export type SchemaEmailFormat =
  /** HTML plus a plain-text alternative; the email app picks. */
  | 'BOTH'
  /** HTML only (`text/html`). */
  | 'HTML'
  /** Text only (`text/plain`). Opens can't be tracked. */
  | 'PLAIN';

/**
 * A form of a brand. Every submission is stored; subscribing the submitter
 * to the form's list depends on `subscribeMode`.
 */
export type SchemaForm = {
  __typename?: 'Form';
  /** When the form was created. */
  createdAt: Scalars['DateTime']['output'];
  /** The form's fields, in order. */
  fields: Array<SchemaFormField>;
  /** Pass this to `submitForm` as `formId`. */
  id: Scalars['FormId']['output'];
  /**
   * The list submitters are subscribed to. Null when the form has none,
   * its list was deleted, or the caller cannot read lists.
   */
  list: Maybe<SchemaList>;
  /** Name shown in the app. */
  name: Scalars['String']['output'];
  /** Number of stored submissions. */
  submissionCount: Scalars['Int']['output'];
  /** Stored submissions, newest first. `search` matches email or name. */
  submissions: SchemaFormSubmissionConnection;
  /** When a submission subscribes the submitter. */
  subscribeMode: SchemaFormSubscribeMode;
  /** When the form's definition last changed. */
  updatedAt: Scalars['DateTime']['output'];
};


/**
 * A form of a brand. Every submission is stored; subscribing the submitter
 * to the form's list depends on `subscribeMode`.
 */
export type SchemaFormSubmissionsArgs = {
  after: InputMaybe<Scalars['String']['input']>;
  before: InputMaybe<Scalars['String']['input']>;
  first: InputMaybe<Scalars['Int']['input']>;
  last: InputMaybe<Scalars['Int']['input']>;
  search: InputMaybe<Scalars['String']['input']>;
};

export type SchemaFormConnection = {
  __typename?: 'FormConnection';
  /** A list of edges. */
  edges: Array<SchemaFormEdge>;
  /** A list of nodes. */
  nodes: Array<SchemaForm>;
  /** Information to aid in pagination. */
  pageInfo: SchemaPageInfo;
  /** Total number of items across all pages. */
  totalCount: Scalars['Int']['output'];
};

/** The consent recorded with a submission. */
export type SchemaFormConsent = {
  __typename?: 'FormConsent';
  /** When the consent was given. */
  givenAt: Scalars['DateTime']['output'];
  /** Consent to marketing email. */
  marketing: Scalars['Boolean']['output'];
  /** Consent to storing and processing the submission (always true). */
  processing: Scalars['Boolean']['output'];
  /** The consent wording shown to the person. */
  text: Maybe<Scalars['String']['output']>;
};

/** Consent given with a submission. */
export type SchemaFormConsentInput = {
  /** When the person gave consent. */
  givenAt: Scalars['DateTime']['input'];
  /**
   * Consent to marketing email. A WITH_MARKETING_CONSENT form only
   * subscribes when this is true.
   */
  marketing: Scalars['Boolean']['input'];
  /** Consent to storing and processing the submission. Must be true. */
  processing: Scalars['Boolean']['input'];
  /** The consent wording shown to the person (at most 5000 characters). */
  text?: InputMaybe<Scalars['String']['input']>;
};

/** An edge in a connection. */
export type SchemaFormEdge = {
  __typename?: 'FormEdge';
  /** A cursor for use in pagination */
  cursor: Scalars['String']['output'];
  /** The item at the end of the edge */
  node: SchemaForm;
};

/** A field of a form. Submissions send its value under `fields.<name>`. */
export type SchemaFormField = {
  __typename?: 'FormField';
  /** Help text shown with the field. */
  hint: Maybe<Scalars['String']['output']>;
  /** Type of the value. */
  kind: SchemaFormFieldKind;
  /** Human-readable label. */
  label: Maybe<Scalars['String']['output']>;
  /** Key of the value in a submission's `fields`. */
  name: Scalars['String']['output'];
  /**
   * The choices of a SELECT, RADIO or MULTI_SELECT field; empty for other
   * kinds.
   */
  options: Array<SchemaFormFieldOption>;
  /** Placeholder shown in an empty input. */
  placeholder: Maybe<Scalars['String']['output']>;
  /**
   * Submissions without a value (missing, null, an empty string or an
   * empty array) are rejected, and a required CHECKBOX must be true.
   */
  required: Scalars['Boolean']['output'];
  /**
   * When the submission subscribes, the value is copied to the list's
   * custom field of the same name (DATE to a Date field, every other kind
   * to a Text field; MULTI_SELECT choices joined with `, `).
   */
  syncToList: Scalars['Boolean']['output'];
};

/** A form field definition. */
export type SchemaFormFieldInput = {
  /** Help text shown with the field (at most 500 characters). */
  hint?: InputMaybe<Scalars['String']['input']>;
  /** Type of the value. */
  kind: SchemaFormFieldKind;
  /** Human-readable label (at most 200 characters). */
  label?: InputMaybe<Scalars['String']['input']>;
  /**
   * Key of the value in submissions: letters, digits and most
   * punctuation except `:`, `[`, `]`; unique (case-insensitive). `email`,
   * `name`, `locale` and `message` are reserved.
   */
  name: Scalars['String']['input'];
  /**
   * Choices, required for SELECT, RADIO and MULTI_SELECT (1 to 100) and
   * not allowed for other kinds.
   */
  options?: Array<SchemaFormFieldOptionInput>;
  /** Placeholder shown in an empty input (at most 150 characters). */
  placeholder?: InputMaybe<Scalars['String']['input']>;
  /**
   * Reject submissions without a value (missing, null, an empty string or
   * an empty array); a required CHECKBOX must be true.
   */
  required?: Scalars['Boolean']['input'];
  /**
   * Copy the value to the list's custom field of the same name when the
   * submission subscribes. The list must have that field (DATE needs a
   * Date field; every other kind a Text field).
   */
  syncToList?: Scalars['Boolean']['input'];
};

/** Type of a form field's value. */
export type SchemaFormFieldKind =
  /**
   * A single yes/no checkbox: a JSON boolean. A required checkbox must be
   * `true`, like HTML `required`.
   */
  | 'CHECKBOX'
  /**
   * A calendar date, sent as `YYYY-MM-DD` or a Unix epoch and stored as
   * `YYYY-MM-DD`.
   */
  | 'DATE'
  /** An email address, stored lowercased. */
  | 'EMAIL'
  /** Multi-line text (a string), at most 10000 characters. */
  | 'LONG_TEXT'
  /**
   * Any of the field's options: a JSON array of distinct option values.
   * Exported to CSV joined with `; `.
   */
  | 'MULTI_SELECT'
  /** A number (JSON number or numeric string), stored as a JSON number. */
  | 'NUMBER'
  /**
   * A phone number (a string): digits, spaces and `+-()`, 5 to 40
   * characters.
   */
  | 'PHONE'
  /**
   * One of the field's option values (exact match), shown as radio
   * buttons.
   */
  | 'RADIO'
  /** One of the field's option values (exact match), shown as a dropdown. */
  | 'SELECT'
  /** One line of text (a string), at most 2000 characters. */
  | 'TEXT'
  /** An absolute http(s) URL. */
  | 'URL';

/** A choice of a SELECT, RADIO or MULTI_SELECT field. */
export type SchemaFormFieldOption = {
  __typename?: 'FormFieldOption';
  /** Text shown for the choice; null means show the value. */
  label: Maybe<Scalars['String']['output']>;
  /** The value submitted and stored. */
  value: Scalars['String']['output'];
};

/** A choice of a SELECT, RADIO or MULTI_SELECT field. */
export type SchemaFormFieldOptionInput = {
  /**
   * Text shown for the choice, at most 150 characters (defaults to the
   * value).
   */
  label?: InputMaybe<Scalars['String']['input']>;
  /**
   * The value submitted and stored: at most 100 characters, unique within
   * the field (case-sensitive).
   */
  value: Scalars['String']['input'];
};

/** A form's full definition (create and replace). */
export type SchemaFormInput = {
  /** At most 50 fields, in display order. */
  fields?: Array<SchemaFormFieldInput>;
  /**
   * List of the form's brand to subscribe people to. Required unless the
   * mode is NEVER. With any other mode the caller also needs
   * `subscribers:write` and `lists:read` (FORBIDDEN otherwise): binding
   * the list is what lets `submitForm` subscribe people with only
   * `forms:write`.
   */
  listId?: InputMaybe<Scalars['ListId']['input']>;
  /** At most 150 characters. */
  name: Scalars['String']['input'];
  /** When a submission subscribes the submitter. */
  subscribeMode: SchemaFormSubscribeMode;
};

/**
 * Where a submission came from. Values are trimmed and cut to length
 * (page URL 2000 characters, the rest 500), never rejected.
 */
export type SchemaFormSourceInput = {
  /**
   * Page the form was submitted from; also stored as the subscriber's
   * referrer.
   */
  pageUrl?: InputMaybe<Scalars['String']['input']>;
  /** Referrer of that page. */
  referrer?: InputMaybe<Scalars['String']['input']>;
  /** `utm_campaign` of the page URL. */
  utmCampaign?: InputMaybe<Scalars['String']['input']>;
  /** `utm_content` of the page URL. */
  utmContent?: InputMaybe<Scalars['String']['input']>;
  /** `utm_medium` of the page URL. */
  utmMedium?: InputMaybe<Scalars['String']['input']>;
  /** `utm_source` of the page URL. */
  utmSource?: InputMaybe<Scalars['String']['input']>;
  /** `utm_term` of the page URL. */
  utmTerm?: InputMaybe<Scalars['String']['input']>;
};

/** One stored submission of a form. */
export type SchemaFormSubmission = {
  __typename?: 'FormSubmission';
  /** The consent given with the submission. */
  consent: SchemaFormConsent;
  /** ISO 3166-1 alpha-2 country of the client IP, when known. */
  country: Maybe<Scalars['String']['output']>;
  /** When the submission was stored. */
  createdAt: Scalars['DateTime']['output'];
  /** Lowercased email address. */
  email: Scalars['String']['output'];
  /**
   * Field name → value, as validated against the form: text as strings,
   * dates as `YYYY-MM-DD`, numbers and checkboxes as JSON numbers and
   * booleans, MULTI_SELECT as an array of option values.
   */
  fields: Scalars['JSON']['output'];
  /** The form, or null when the caller cannot read forms. */
  form: Maybe<SchemaForm>;
  /** Identifier of the stored submission. */
  id: Scalars['FormSubmissionId']['output'];
  /** Language tag sent with the submission, e.g. `en` or `pt-BR`. */
  locale: Maybe<Scalars['String']['output']>;
  /** Free-text message. */
  message: Maybe<Scalars['String']['output']>;
  /** The submitter's name, when given. */
  name: Maybe<Scalars['String']['output']>;
  /**
   * Result of subscribing the submitter; null when the form did not
   * subscribe them or the subscribe step has not finished.
   */
  outcome: Maybe<SchemaSubscribeOutcome>;
  /** Page the form was submitted from. */
  pageUrl: Maybe<Scalars['String']['output']>;
  /** Referrer of that page. */
  referrer: Maybe<Scalars['String']['output']>;
  /**
   * The subscriber the submission created or updated. Null when nobody
   * was subscribed, the subscriber was deleted, or the caller cannot read
   * subscribers.
   */
  subscriber: Maybe<SchemaSubscriber>;
  /**
   * UTM parameters: an object with any of `source`, `medium`,
   * `campaign`, `term` and `content`.
   */
  utm: Maybe<Scalars['JSON']['output']>;
};

export type SchemaFormSubmissionConnection = {
  __typename?: 'FormSubmissionConnection';
  /** A list of edges. */
  edges: Array<SchemaFormSubmissionEdge>;
  /** A list of nodes. */
  nodes: Array<SchemaFormSubmission>;
  /** Information to aid in pagination. */
  pageInfo: SchemaPageInfo;
  /** Total number of items across all pages. */
  totalCount: Scalars['Int']['output'];
};

/** An edge in a connection. */
export type SchemaFormSubmissionEdge = {
  __typename?: 'FormSubmissionEdge';
  /** A cursor for use in pagination */
  cursor: Scalars['String']['output'];
  /** The item at the end of the edge */
  node: SchemaFormSubmission;
};

/** When a submission subscribes the submitter to the form's list. */
export type SchemaFormSubscribeMode =
  /** Every submission subscribes the submitter. */
  | 'ALWAYS'
  /** Submissions are stored; nobody is subscribed. */
  | 'NEVER'
  /** Only submissions with `consent.marketing` subscribe. */
  | 'WITH_MARKETING_CONSENT';

export type SchemaHousekeepingAction =
  /** Remove duplicate emails within the list. */
  | 'DEDUPE'
  /** Delete unsubscribed/bounced/complained subscribers inactive for `days`. */
  | 'PURGE_INACTIVE'
  /** Delete subscribers who clicked none of the last campaigns within `days`. */
  | 'PURGE_NO_CLICKS'
  /** Delete subscribers who opened none of the last campaigns within `days`. */
  | 'PURGE_NO_OPENS'
  /** Delete unconfirmed subscribers older than `days`. */
  | 'PURGE_UNCONFIRMED';

export type SchemaImportJob = {
  __typename?: 'ImportJob';
  affected: Scalars['Int']['output'];
  error: Maybe<Scalars['String']['output']>;
  filename: Maybe<Scalars['String']['output']>;
  finishedAt: Maybe<Scalars['DateTime']['output']>;
  id: Scalars['ImportJobId']['output'];
  list: SchemaList;
  mode: SchemaImportMode;
  processedRows: Scalars['Int']['output'];
  skipped: Scalars['Int']['output'];
  /** GET /files/imports/{jobId}/skipped.csv when skipped > 0. */
  skippedRowsUrl: Maybe<Scalars['String']['output']>;
  startedAt: Scalars['DateTime']['output'];
  status: SchemaImportStatus;
  totalRows: Maybe<Scalars['Int']['output']>;
};

export type SchemaImportMode =
  /** Insert new rows, skip existing. */
  | 'ADD'
  /** Permanently delete matching rows. */
  | 'DELETE'
  /** Mark matching rows unsubscribed. */
  | 'UNSUBSCRIBE'
  /** Update name/custom fields of existing rows. */
  | 'UPDATE';

export type SchemaImportStatus =
  | 'CANCELLED'
  | 'COMPLETED'
  | 'FAILED'
  | 'QUEUED'
  | 'RUNNING';

export type SchemaLinkCheck = {
  __typename?: 'LinkCheck';
  httpStatus: Maybe<Scalars['Int']['output']>;
  state: SchemaLinkCheckState;
  url: Scalars['String']['output'];
};

export type SchemaLinkCheckState =
  | 'BROKEN'
  | 'OK'
  | 'UNREACHABLE';

export type SchemaLinkClicks = {
  __typename?: 'LinkClicks';
  clicks: Scalars['Int']['output'];
  uniqueClicks: Scalars['Int']['output'];
  url: Scalars['String']['output'];
};

export type SchemaList = {
  __typename?: 'List';
  alreadySubscribedUrl: Maybe<Scalars['String']['output']>;
  autoresponders: SchemaAutoresponderConnection;
  brand: SchemaBrand;
  /** Redirect after double opt-in confirmation. */
  confirmUrl: Maybe<Scalars['String']['output']>;
  confirmationEmail: SchemaListEmailSettings;
  counts: SchemaListCounts;
  customFields: Array<SchemaCustomField>;
  doubleOptIn: Scalars['Boolean']['output'];
  embed: SchemaListEmbed;
  gdprEnabled: Scalars['Boolean']['output'];
  goodbyeEmail: SchemaListEmailSettings;
  growth: Array<SchemaDailyStat>;
  hidden: Scalars['Boolean']['output'];
  id: Scalars['ListId']['output'];
  /** Most recent import job for this list, if any (running or finished). */
  latestImport: Maybe<SchemaImportJob>;
  /**
   * Subscribers per country (`subscribers.country`, `??` when unknown),
   * most common first.
   */
  locations: Array<SchemaCountryCount>;
  marketingPermission: Maybe<Scalars['String']['output']>;
  /** Merge tags available for this list (built-ins + custom fields). */
  mergeTags: Array<SchemaMergeTag>;
  name: Scalars['String']['output'];
  noConsentUrl: Maybe<Scalars['String']['output']>;
  /**
   * Liquid tag presets for the editor: built-ins plus this list's custom
   * fields and segments.
   */
  personalization: SchemaPersonalization;
  reconsentSuccessUrl: Maybe<Scalars['String']['output']>;
  segments: SchemaSegmentConnection;
  /** Redirect after successful single opt-in subscribe. */
  subscribedUrl: Maybe<Scalars['String']['output']>;
  subscribers: SchemaSubscriberConnection;
  thankYouEmail: SchemaListEmailSettings;
  /** Require an explicit confirmation click before unsubscribing. */
  unsubscribeConfirm: Scalars['Boolean']['output'];
  /** Unsubscribing from this list unsubscribes from all lists in the brand. */
  unsubscribeFromAllLists: Scalars['Boolean']['output'];
  unsubscribedUrl: Maybe<Scalars['String']['output']>;
  whatToExpect: Maybe<Scalars['String']['output']>;
};


export type SchemaListAutorespondersArgs = {
  after: InputMaybe<Scalars['String']['input']>;
  before: InputMaybe<Scalars['String']['input']>;
  first: InputMaybe<Scalars['Int']['input']>;
  last: InputMaybe<Scalars['Int']['input']>;
};


export type SchemaListGrowthArgs = {
  days?: InputMaybe<Scalars['Int']['input']>;
};


export type SchemaListLocationsArgs = {
  first?: InputMaybe<Scalars['Int']['input']>;
};


export type SchemaListSegmentsArgs = {
  after: InputMaybe<Scalars['String']['input']>;
  before: InputMaybe<Scalars['String']['input']>;
  first: InputMaybe<Scalars['Int']['input']>;
  last: InputMaybe<Scalars['Int']['input']>;
};


export type SchemaListSubscribersArgs = {
  after: InputMaybe<Scalars['String']['input']>;
  before: InputMaybe<Scalars['String']['input']>;
  first: InputMaybe<Scalars['Int']['input']>;
  last: InputMaybe<Scalars['Int']['input']>;
  search: InputMaybe<Scalars['String']['input']>;
  status?: InputMaybe<SchemaSubscriberStatusFilter>;
};

export type SchemaListConnection = {
  __typename?: 'ListConnection';
  /** A list of edges. */
  edges: Array<SchemaListEdge>;
  /** A list of nodes. */
  nodes: Array<SchemaList>;
  /** Information to aid in pagination. */
  pageInfo: SchemaPageInfo;
  /** Total number of items across all pages. */
  totalCount: Scalars['Int']['output'];
};

export type SchemaListCounts = {
  __typename?: 'ListCounts';
  active: Scalars['Int']['output'];
  bounced: Scalars['Int']['output'];
  complained: Scalars['Int']['output'];
  softBounced: Scalars['Int']['output'];
  total: Scalars['Int']['output'];
  unconfirmed: Scalars['Int']['output'];
  unsubscribed: Scalars['Int']['output'];
};

/** An edge in a connection. */
export type SchemaListEdge = {
  __typename?: 'ListEdge';
  /** A cursor for use in pagination */
  cursor: Scalars['String']['output'];
  /** The item at the end of the edge */
  node: SchemaList;
};

export type SchemaListEmailSettings = {
  __typename?: 'ListEmailSettings';
  /** HTML body. */
  body: Maybe<Scalars['String']['output']>;
  enabled: Scalars['Boolean']['output'];
  /**
   * Confirmation email of a double opt-in list whose custom body has no
   * `{{ links.confirm }}` / `[confirmation_link]` (subscribers can't
   * confirm). Always false for the other list emails.
   */
  missingConfirmationLink: Scalars['Boolean']['output'];
  subject: Maybe<Scalars['String']['output']>;
};

export type SchemaListEmailSettingsInput = {
  body?: InputMaybe<Scalars['String']['input']>;
  enabled: Scalars['Boolean']['input'];
  subject?: InputMaybe<Scalars['String']['input']>;
};

export type SchemaListEmbed = {
  __typename?: 'ListEmbed';
  /** Copy-paste HTML form posting to the public subscribe endpoint. */
  htmlForm: Scalars['String']['output'];
  /** Copy-paste iframe embed. */
  iframe: Scalars['String']['output'];
  /** Public hosted subscribe page (Next.js /subscribe/[listToken]). */
  subscribeUrl: Scalars['String']['output'];
};

/** A region or city with its unique human openers/clickers. */
export type SchemaLocationCount = {
  __typename?: 'LocationCount';
  count: Scalars['Int']['output'];
  name: Scalars['String']['output'];
};

/**
 * A logic pair (Templatical `LogicPair`: `before` = `open`, `after` =
 * `close`). An empty `close` is a standalone tag such as `{% else %}`
 * (Templatical `LogicTag` with `value` = `open`).
 */
export type SchemaLogicTagDef = {
  __typename?: 'LogicTagDef';
  close: Scalars['String']['output'];
  description: Maybe<Scalars['String']['output']>;
  group: Maybe<Scalars['String']['output']>;
  label: Scalars['String']['output'];
  open: Scalars['String']['output'];
};

export type SchemaLoginInput = {
  email: Scalars['String']['input'];
  password: Scalars['String']['input'];
  /** Extend session lifetime (30 days instead of 12 hours). */
  remember?: InputMaybe<Scalars['Boolean']['input']>;
};

export type SchemaLoginResult = {
  __typename?: 'LoginResult';
  /** Present when status is OK. */
  me: Maybe<SchemaMe>;
  status: SchemaLoginStatus;
};

export type SchemaLoginStatus =
  /** Password accepted; a short-lived pending-2FA cookie was set. Call verifyTwoFactor. */
  | 'NEEDS_TWO_FACTOR'
  /** Session cookie `mailer_session` was set. */
  | 'OK';

export type SchemaMe = {
  __typename?: 'Me';
  /**
   * API keys you manage (the owner sees every key of the account).
   * Browser session only.
   */
  apiKeys: SchemaApiKeyConnection;
  /** Brands the caller may access; null = every brand of the account. */
  brandScope: Maybe<Array<Scalars['BrandId']['output']>>;
  company: Maybe<Scalars['String']['output']>;
  email: Scalars['String']['output'];
  id: Scalars['UserId']['output'];
  kind: SchemaUserKind;
  language: Maybe<Scalars['String']['output']>;
  name: Maybe<Scalars['String']['output']>;
  /**
   * Effective scopes of this request (an API key's are narrowed to the
   * key).
   */
  scopes: Array<SchemaScope>;
  sendRate: Maybe<Scalars['Int']['output']>;
  ses: Maybe<SchemaSesSettings>;
  strictDelete: Scalars['Boolean']['output'];
  /** Team members of the account you can manage (needs `TEAM_READ`). */
  teamMembers: SchemaTeamMemberConnection;
  timezone: Maybe<Scalars['String']['output']>;
  twoFactorEnabled: Scalars['Boolean']['output'];
};


export type SchemaMeApiKeysArgs = {
  after: InputMaybe<Scalars['String']['input']>;
  before: InputMaybe<Scalars['String']['input']>;
  first: InputMaybe<Scalars['Int']['input']>;
  last: InputMaybe<Scalars['Int']['input']>;
};


export type SchemaMeTeamMembersArgs = {
  after: InputMaybe<Scalars['String']['input']>;
  before: InputMaybe<Scalars['String']['input']>;
  first: InputMaybe<Scalars['Int']['input']>;
  last: InputMaybe<Scalars['Int']['input']>;
};

export type SchemaMediaAsset = {
  __typename?: 'MediaAsset';
  alt: Maybe<Scalars['String']['output']>;
  createdAt: Scalars['DateTime']['output'];
  filename: Scalars['String']['output'];
  height: Maybe<Scalars['Int']['output']>;
  id: Scalars['MediaAssetId']['output'];
  mimeType: Maybe<Scalars['String']['output']>;
  size: Maybe<Scalars['Int']['output']>;
  thumbnailUrl: Maybe<Scalars['String']['output']>;
  url: Scalars['String']['output'];
  width: Maybe<Scalars['Int']['output']>;
};

export type SchemaMediaAssetConnection = {
  __typename?: 'MediaAssetConnection';
  /** A list of edges. */
  edges: Array<SchemaMediaAssetEdge>;
  /** A list of nodes. */
  nodes: Array<SchemaMediaAsset>;
  /** Information to aid in pagination. */
  pageInfo: SchemaPageInfo;
  /** Total number of items across all pages. */
  totalCount: Scalars['Int']['output'];
};

/** An edge in a connection. */
export type SchemaMediaAssetEdge = {
  __typename?: 'MediaAssetEdge';
  /** A cursor for use in pagination */
  cursor: Scalars['String']['output'];
  /** The item at the end of the edge */
  node: SchemaMediaAsset;
};

export type SchemaMergeTag = {
  __typename?: 'MergeTag';
  description: Maybe<Scalars['String']['output']>;
  group: Scalars['String']['output'];
  label: Scalars['String']['output'];
  /** Example value for previews. */
  sample: Maybe<Scalars['String']['output']>;
  /** Token as written in content, e.g. `[Name]` or `[unsubscribe]`. */
  value: Scalars['String']['output'];
};

/** A value tag (Templatical `MergeTag`). */
export type SchemaMergeTagDef = {
  __typename?: 'MergeTagDef';
  description: Maybe<Scalars['String']['output']>;
  group: Maybe<Scalars['String']['output']>;
  label: Scalars['String']['output'];
  /** Example value for previews. */
  sample: Maybe<Scalars['String']['output']>;
  /** Token with delimiters, e.g. `{{ subscriber.first_name | default: "there" }}`. */
  value: Scalars['String']['output'];
};

export type SchemaMutation = {
  __typename?: 'Mutation';
  addBlockedDomains: SchemaBulkResult;
  addCustomField: SchemaList;
  addSubscriber: SchemaSubscriber;
  addSuppressions: SchemaBulkResult;
  beginTotpEnrollment: SchemaTotpEnrollment;
  bulkSubscribers: SchemaBulkResult;
  cancelImport: SchemaImportJob;
  changePassword: Scalars['Boolean']['output'];
  clearBlockedDomains: SchemaBulkResult;
  clearSuppressions: SchemaBulkResult;
  /**
   * Completes `requestDataDeletion`: `token` comes from the emailed link
   * (`/data-deletion/confirm?token=…`). Returns false for invalid or
   * expired tokens.
   */
  confirmDataDeletion: Scalars['Boolean']['output'];
  confirmSubscription: SchemaConfirmResult;
  confirmTotp: SchemaMe;
  /** Create an API key (browser session only). */
  createApiKey: SchemaCreatedApiKey;
  createAutoresponder: SchemaAutoresponder;
  createAutoresponderEmail: SchemaAutoresponderEmail;
  createBrand: SchemaBrand;
  createCampaign: SchemaCampaign;
  /**
   * Named checkpoint of the owner's saved content (Templatical
   * `versionHistory.create`). Save first: the stored content is versioned.
   */
  createContentVersion: SchemaContentVersion;
  /** Create a form in a brand (`forms:write`). */
  createForm: SchemaForm;
  createList: SchemaList;
  createRule: SchemaRule;
  createSegment: SchemaSegment;
  /** Add a team member with access to `brandIds` and `scopes`. */
  createTeamMember: SchemaTeamMember;
  createTemplate: SchemaTemplate;
  deleteAutoresponder: Scalars['Boolean']['output'];
  deleteAutoresponderAttachment: Array<SchemaAttachment>;
  deleteAutoresponderEmail: Scalars['Boolean']['output'];
  deleteBlockedDomain: Scalars['Boolean']['output'];
  deleteBrand: Scalars['Boolean']['output'];
  deleteBrandLogo: SchemaBrand;
  deleteCampaign: Scalars['Boolean']['output'];
  deleteCampaignAttachment: Array<SchemaAttachment>;
  deleteCustomField: SchemaList;
  /** Delete a form and all its submissions (`forms:write`). */
  deleteForm: Scalars['Boolean']['output'];
  deleteList: Scalars['Boolean']['output'];
  deleteMediaAssets: Scalars['Int']['output'];
  deleteRule: Scalars['Boolean']['output'];
  deleteSegment: Scalars['Boolean']['output'];
  deleteSubscriber: Scalars['Boolean']['output'];
  deleteSuppression: Scalars['Boolean']['output'];
  deleteTeamMember: Scalars['Boolean']['output'];
  deleteTemplate: Scalars['Boolean']['output'];
  disableTotp: SchemaMe;
  dismissLinkChecks: SchemaCampaign;
  duplicateAutoresponderEmail: SchemaAutoresponderEmail;
  duplicateBrand: SchemaBrand;
  duplicateCampaign: SchemaCampaign;
  duplicateTemplate: SchemaTemplate;
  /** Fetch remote HTML (server-side, SSRF-guarded) for import. */
  fetchHtmlFromUrl: Scalars['String']['output'];
  importBlockedDomains: SchemaBulkResult;
  importSuppressions: SchemaBulkResult;
  login: SchemaLoginResult;
  logout: Scalars['Boolean']['output'];
  /** Read an uploaded .html file for import. */
  readHtmlUpload: Scalars['String']['output'];
  renameAutoresponder: SchemaAutoresponder;
  /** Sends a confirmation email; deletion happens after the link is clicked. */
  requestDataDeletion: Scalars['Boolean']['output'];
  /** Always returns true (does not reveal whether the email exists). */
  requestPasswordReset: Scalars['Boolean']['output'];
  resetPassword: Scalars['Boolean']['output'];
  /** Clear a stuck scheduler lock (main users only). */
  resetSchedulerLock: Scalars['Boolean']['output'];
  /**
   * Write a version back as the owner's current content and record it as
   * a new version, which is returned (Templatical
   * `versionHistory.restore`).
   */
  restoreContentVersion: SchemaContentVersion;
  resubscribeSubscriber: SchemaSubscriber;
  /** Revoke a key; it stops working immediately (browser session only). */
  revokeApiKey: SchemaApiKey;
  revokeOtherSessions: Scalars['Int']['output'];
  revokeSession: Scalars['Boolean']['output'];
  runHousekeeping: SchemaBulkResult;
  saveCampaignAsTemplate: SchemaTemplate;
  savePreferences: SchemaPreferences;
  scheduleCampaign: SchemaCampaign;
  sendCampaignNow: SchemaCampaign;
  sendTestEmail: Scalars['Boolean']['output'];
  setAutoresponderEmailEnabled: SchemaAutoresponderEmail;
  setListHidden: SchemaList;
  setRuleEnabled: SchemaRule;
  /**
   * Create or update the brand's SES configuration set
   * (`mailer-<brand>`), SNS topic, HTTPS subscription to
   * `/webhooks/sns/events` and event destination (BOUNCE, COMPLAINT,
   * DELIVERY, REJECT, RENDERING_FAILURE).
   */
  setupSesEvents: SchemaSesSetupStatus;
  startSubscriberImport: SchemaImportJob;
  stopCampaign: SchemaCampaign;
  /**
   * Store a submission and, when the form's mode says so, subscribe the
   * submitter to its list through the normal pipeline (double opt-in,
   * confirmation or thank-you email, `subscribe` rules). Someone already
   * subscribed gets their name and synced fields updated, and no email.
   * Everything is validated before anything is written.
   *
   * Submissions are server-to-server: your backend receives the person's
   * form and calls this with an API key that has `forms:write`. Any other
   * caller, including a signed-in browser session, gets FORBIDDEN. There
   * is no public endpoint, hosted page or embed for forms.
   *
   * The key needs no `subscribers:write`: the authority to subscribe
   * people through the form was granted by whoever bound it to its list,
   * as with a public signup form. Someone who unsubscribed from the list
   * is only resubscribed when `consent.marketing` is true; otherwise the
   * outcome is UNSUBSCRIBED.
   */
  submitForm: SchemaSubmitFormResult;
  subscribe: SchemaSubscribeResult;
  unscheduleCampaign: SchemaCampaign;
  unsubscribe: SchemaUnsubscribeResult;
  unsubscribeSubscriber: SchemaSubscriber;
  /** Change a key's name, brands, scopes or expiry (browser session only). */
  updateApiKey: SchemaApiKey;
  updateAutoresponderEmail: SchemaAutoresponderEmail;
  updateAutoresponderEmailContent: SchemaAutoresponderEmail;
  updateBrand: SchemaBrand;
  updateCampaign: SchemaCampaign;
  /** Save the audience without sending (draft). */
  updateCampaignAudience: SchemaCampaign;
  updateCampaignContent: SchemaCampaign;
  /**
   * Replace a form's definition (`forms:write`). Stored submissions keep
   * their values.
   */
  updateForm: SchemaForm;
  updateList: SchemaList;
  updateProfile: SchemaMe;
  updateRule: SchemaRule;
  updateSegment: SchemaSegment;
  updateSesCredentials: SchemaMe;
  updateSubscriber: SchemaSubscriber;
  /** Change a team member's name, brands and scopes. */
  updateTeamMember: SchemaTeamMember;
  updateTemplate: SchemaTemplate;
  updateTemplateContent: SchemaTemplate;
  uploadAutoresponderAttachment: Array<SchemaAttachment>;
  uploadBrandLogo: SchemaBrand;
  uploadCampaignAttachment: Array<SchemaAttachment>;
  uploadMediaAsset: SchemaMediaAsset;
  verifySesIdentity: SchemaSesIdentityStatus;
  verifyTwoFactor: SchemaLoginResult;
};


export type SchemaMutationAddBlockedDomainsArgs = {
  brandId: Scalars['BrandId']['input'];
  domains: Array<Scalars['String']['input']>;
};


export type SchemaMutationAddCustomFieldArgs = {
  listId: Scalars['ListId']['input'];
  name: Scalars['String']['input'];
  type: SchemaCustomFieldType;
};


export type SchemaMutationAddSubscriberArgs = {
  input: SchemaAddSubscriberInput;
  listId: Scalars['ListId']['input'];
};


export type SchemaMutationAddSuppressionsArgs = {
  brandId: Scalars['BrandId']['input'];
  emails: Array<Scalars['String']['input']>;
};


export type SchemaMutationBulkSubscribersArgs = {
  action: SchemaBulkSubscriberAction;
  ids: Array<Scalars['SubscriberId']['input']>;
  listId: Scalars['ListId']['input'];
};


export type SchemaMutationCancelImportArgs = {
  id: Scalars['ImportJobId']['input'];
};


export type SchemaMutationChangePasswordArgs = {
  input: SchemaChangePasswordInput;
};


export type SchemaMutationClearBlockedDomainsArgs = {
  brandId: Scalars['BrandId']['input'];
};


export type SchemaMutationClearSuppressionsArgs = {
  brandId: Scalars['BrandId']['input'];
};


export type SchemaMutationConfirmDataDeletionArgs = {
  token: Scalars['String']['input'];
};


export type SchemaMutationConfirmSubscriptionArgs = {
  listToken: Scalars['ListId']['input'];
  subscriberToken: Scalars['SubscriberId']['input'];
};


export type SchemaMutationConfirmTotpArgs = {
  code: Scalars['String']['input'];
};


export type SchemaMutationCreateApiKeyArgs = {
  input: SchemaApiKeyInput;
};


export type SchemaMutationCreateAutoresponderArgs = {
  input: SchemaCreateAutoresponderInput;
};


export type SchemaMutationCreateAutoresponderEmailArgs = {
  autoresponderId: Scalars['AutoresponderId']['input'];
  input: SchemaAutoresponderEmailInput;
};


export type SchemaMutationCreateBrandArgs = {
  input: SchemaBrandInput;
};


export type SchemaMutationCreateCampaignArgs = {
  brandId: Scalars['BrandId']['input'];
  input: SchemaCreateCampaignInput;
};


export type SchemaMutationCreateContentVersionArgs = {
  input: SchemaCreateContentVersionInput;
};


export type SchemaMutationCreateFormArgs = {
  brandId: Scalars['BrandId']['input'];
  input: SchemaFormInput;
};


export type SchemaMutationCreateListArgs = {
  brandId: Scalars['BrandId']['input'];
  input: SchemaCreateListInput;
};


export type SchemaMutationCreateRuleArgs = {
  brandId: Scalars['BrandId']['input'];
  input: SchemaRuleInput;
};


export type SchemaMutationCreateSegmentArgs = {
  input: SchemaCreateSegmentInput;
};


export type SchemaMutationCreateTeamMemberArgs = {
  input: SchemaTeamMemberInput;
};


export type SchemaMutationCreateTemplateArgs = {
  brandId: Scalars['BrandId']['input'];
  input: SchemaCreateTemplateInput;
};


export type SchemaMutationDeleteAutoresponderArgs = {
  id: Scalars['AutoresponderId']['input'];
};


export type SchemaMutationDeleteAutoresponderAttachmentArgs = {
  filename: Scalars['String']['input'];
  id: Scalars['AresEmailId']['input'];
};


export type SchemaMutationDeleteAutoresponderEmailArgs = {
  id: Scalars['AresEmailId']['input'];
};


export type SchemaMutationDeleteBlockedDomainArgs = {
  id: Scalars['BlockedDomainId']['input'];
};


export type SchemaMutationDeleteBrandArgs = {
  id: Scalars['BrandId']['input'];
};


export type SchemaMutationDeleteBrandLogoArgs = {
  id: Scalars['BrandId']['input'];
};


export type SchemaMutationDeleteCampaignArgs = {
  id: Scalars['CampaignId']['input'];
};


export type SchemaMutationDeleteCampaignAttachmentArgs = {
  filename: Scalars['String']['input'];
  id: Scalars['CampaignId']['input'];
};


export type SchemaMutationDeleteCustomFieldArgs = {
  listId: Scalars['ListId']['input'];
  name: Scalars['String']['input'];
};


export type SchemaMutationDeleteFormArgs = {
  id: Scalars['FormId']['input'];
};


export type SchemaMutationDeleteListArgs = {
  id: Scalars['ListId']['input'];
};


export type SchemaMutationDeleteMediaAssetsArgs = {
  ids: Array<Scalars['MediaAssetId']['input']>;
};


export type SchemaMutationDeleteRuleArgs = {
  id: Scalars['RuleId']['input'];
};


export type SchemaMutationDeleteSegmentArgs = {
  id: Scalars['SegmentId']['input'];
};


export type SchemaMutationDeleteSubscriberArgs = {
  id: Scalars['SubscriberId']['input'];
};


export type SchemaMutationDeleteSuppressionArgs = {
  id: Scalars['SuppressionId']['input'];
};


export type SchemaMutationDeleteTeamMemberArgs = {
  id: Scalars['UserId']['input'];
};


export type SchemaMutationDeleteTemplateArgs = {
  id: Scalars['TemplateId']['input'];
};


export type SchemaMutationDisableTotpArgs = {
  code: Scalars['String']['input'];
};


export type SchemaMutationDismissLinkChecksArgs = {
  id: Scalars['CampaignId']['input'];
};


export type SchemaMutationDuplicateAutoresponderEmailArgs = {
  id: Scalars['AresEmailId']['input'];
};


export type SchemaMutationDuplicateBrandArgs = {
  id: Scalars['BrandId']['input'];
};


export type SchemaMutationDuplicateCampaignArgs = {
  id: Scalars['CampaignId']['input'];
};


export type SchemaMutationDuplicateTemplateArgs = {
  id: Scalars['TemplateId']['input'];
};


export type SchemaMutationFetchHtmlFromUrlArgs = {
  brandId: Scalars['BrandId']['input'];
  url: Scalars['String']['input'];
};


export type SchemaMutationImportBlockedDomainsArgs = {
  brandId: Scalars['BrandId']['input'];
  file: Scalars['Upload']['input'];
};


export type SchemaMutationImportSuppressionsArgs = {
  brandId: Scalars['BrandId']['input'];
  file: Scalars['Upload']['input'];
};


export type SchemaMutationLoginArgs = {
  input: SchemaLoginInput;
};


export type SchemaMutationReadHtmlUploadArgs = {
  file: Scalars['Upload']['input'];
};


export type SchemaMutationRenameAutoresponderArgs = {
  id: Scalars['AutoresponderId']['input'];
  name: Scalars['String']['input'];
};


export type SchemaMutationRequestDataDeletionArgs = {
  email: Scalars['String']['input'];
  listToken: Scalars['ListId']['input'];
};


export type SchemaMutationRequestPasswordResetArgs = {
  email: Scalars['String']['input'];
};


export type SchemaMutationResetPasswordArgs = {
  password: Scalars['String']['input'];
  token: Scalars['String']['input'];
};


export type SchemaMutationRestoreContentVersionArgs = {
  id: Scalars['ContentVersionId']['input'];
};


export type SchemaMutationResubscribeSubscriberArgs = {
  id: Scalars['SubscriberId']['input'];
};


export type SchemaMutationRevokeApiKeyArgs = {
  id: Scalars['ApiKeyId']['input'];
};


export type SchemaMutationRevokeSessionArgs = {
  id: Scalars['SessionId']['input'];
};


export type SchemaMutationRunHousekeepingArgs = {
  action: SchemaHousekeepingAction;
  days: InputMaybe<Scalars['Int']['input']>;
  listId: Scalars['ListId']['input'];
};


export type SchemaMutationSaveCampaignAsTemplateArgs = {
  id: Scalars['CampaignId']['input'];
  name: Scalars['String']['input'];
};


export type SchemaMutationSavePreferencesArgs = {
  listToken: Scalars['ListId']['input'];
  subscribedLists: Array<Scalars['ListId']['input']>;
  subscriberToken: Scalars['SubscriberId']['input'];
};


export type SchemaMutationScheduleCampaignArgs = {
  id: Scalars['CampaignId']['input'];
  input: SchemaScheduleCampaignInput;
};


export type SchemaMutationSendCampaignNowArgs = {
  audience: SchemaAudienceInput;
  id: Scalars['CampaignId']['input'];
};


export type SchemaMutationSendTestEmailArgs = {
  input: SchemaSendTestEmailInput;
};


export type SchemaMutationSetAutoresponderEmailEnabledArgs = {
  enabled: Scalars['Boolean']['input'];
  id: Scalars['AresEmailId']['input'];
};


export type SchemaMutationSetListHiddenArgs = {
  hidden: Scalars['Boolean']['input'];
  id: Scalars['ListId']['input'];
};


export type SchemaMutationSetRuleEnabledArgs = {
  enabled: Scalars['Boolean']['input'];
  id: Scalars['RuleId']['input'];
};


export type SchemaMutationSetupSesEventsArgs = {
  brandId: Scalars['BrandId']['input'];
};


export type SchemaMutationStartSubscriberImportArgs = {
  input: SchemaStartImportInput;
};


export type SchemaMutationStopCampaignArgs = {
  id: Scalars['CampaignId']['input'];
};


export type SchemaMutationSubmitFormArgs = {
  input: SchemaSubmitFormInput;
};


export type SchemaMutationSubscribeArgs = {
  input: SchemaPublicSubscribeInput;
};


export type SchemaMutationUnscheduleCampaignArgs = {
  id: Scalars['CampaignId']['input'];
};


export type SchemaMutationUnsubscribeArgs = {
  listToken: Scalars['ListId']['input'];
  subscriberToken: Scalars['SubscriberId']['input'];
};


export type SchemaMutationUnsubscribeSubscriberArgs = {
  id: Scalars['SubscriberId']['input'];
};


export type SchemaMutationUpdateApiKeyArgs = {
  id: Scalars['ApiKeyId']['input'];
  input: SchemaApiKeyInput;
};


export type SchemaMutationUpdateAutoresponderEmailArgs = {
  id: Scalars['AresEmailId']['input'];
  input: SchemaAutoresponderEmailInput;
};


export type SchemaMutationUpdateAutoresponderEmailContentArgs = {
  content: SchemaEmailContentInput;
  id: Scalars['AresEmailId']['input'];
};


export type SchemaMutationUpdateBrandArgs = {
  id: Scalars['BrandId']['input'];
  input: SchemaBrandInput;
};


export type SchemaMutationUpdateCampaignArgs = {
  id: Scalars['CampaignId']['input'];
  input: SchemaUpdateCampaignInput;
};


export type SchemaMutationUpdateCampaignAudienceArgs = {
  audience: SchemaAudienceInput;
  id: Scalars['CampaignId']['input'];
};


export type SchemaMutationUpdateCampaignContentArgs = {
  content: SchemaEmailContentInput;
  id: Scalars['CampaignId']['input'];
};


export type SchemaMutationUpdateFormArgs = {
  id: Scalars['FormId']['input'];
  input: SchemaFormInput;
};


export type SchemaMutationUpdateListArgs = {
  id: Scalars['ListId']['input'];
  input: SchemaUpdateListInput;
};


export type SchemaMutationUpdateProfileArgs = {
  input: SchemaUpdateProfileInput;
};


export type SchemaMutationUpdateRuleArgs = {
  id: Scalars['RuleId']['input'];
  input: SchemaRuleInput;
};


export type SchemaMutationUpdateSegmentArgs = {
  id: Scalars['SegmentId']['input'];
  input: SchemaUpdateSegmentInput;
};


export type SchemaMutationUpdateSesCredentialsArgs = {
  input: SchemaSesCredentialsInput;
};


export type SchemaMutationUpdateSubscriberArgs = {
  id: Scalars['SubscriberId']['input'];
  input: SchemaUpdateSubscriberInput;
};


export type SchemaMutationUpdateTeamMemberArgs = {
  id: Scalars['UserId']['input'];
  input: SchemaUpdateTeamMemberInput;
};


export type SchemaMutationUpdateTemplateArgs = {
  id: Scalars['TemplateId']['input'];
  input: SchemaUpdateTemplateInput;
};


export type SchemaMutationUpdateTemplateContentArgs = {
  content: SchemaEmailContentInput;
  id: Scalars['TemplateId']['input'];
};


export type SchemaMutationUploadAutoresponderAttachmentArgs = {
  file: Scalars['Upload']['input'];
  id: Scalars['AresEmailId']['input'];
};


export type SchemaMutationUploadBrandLogoArgs = {
  file: Scalars['Upload']['input'];
  id: Scalars['BrandId']['input'];
};


export type SchemaMutationUploadCampaignAttachmentArgs = {
  file: Scalars['Upload']['input'];
  id: Scalars['CampaignId']['input'];
};


export type SchemaMutationUploadMediaAssetArgs = {
  alt: InputMaybe<Scalars['String']['input']>;
  brandId: Scalars['BrandId']['input'];
  file: Scalars['Upload']['input'];
};


export type SchemaMutationVerifySesIdentityArgs = {
  brandId: Scalars['BrandId']['input'];
};


export type SchemaMutationVerifyTwoFactorArgs = {
  code: Scalars['String']['input'];
};

/** Information about pagination in a connection */
export type SchemaPageInfo = {
  __typename?: 'PageInfo';
  /** When paginating forwards, the cursor to continue. */
  endCursor: Maybe<Scalars['String']['output']>;
  /** When paginating forwards, are there more items? */
  hasNextPage: Scalars['Boolean']['output'];
  /** When paginating backwards, are there more items? */
  hasPreviousPage: Scalars['Boolean']['output'];
  /** When paginating backwards, the cursor to continue. */
  startCursor: Maybe<Scalars['String']['output']>;
};

/** Editor configuration for the `liquid` syntax preset. */
export type SchemaPersonalization = {
  __typename?: 'Personalization';
  displayConditions: Array<SchemaDisplayConditionDef>;
  logicTags: Array<SchemaLogicTagDef>;
  mergeTags: Array<SchemaMergeTagDef>;
  /** Always `liquid`. */
  syntax: Scalars['String']['output'];
};

export type SchemaPreferenceList = {
  __typename?: 'PreferenceList';
  listToken: Scalars['ListId']['output'];
  name: Scalars['String']['output'];
  subscribed: Scalars['Boolean']['output'];
};

export type SchemaPreferences = {
  __typename?: 'Preferences';
  brand: SchemaPublicBrand;
  emailMasked: Scalars['String']['output'];
  lists: Array<SchemaPreferenceList>;
};

export type SchemaPublicBrand = {
  __typename?: 'PublicBrand';
  logoUrl: Maybe<Scalars['String']['output']>;
  name: Scalars['String']['output'];
};

export type SchemaPublicListForm = {
  __typename?: 'PublicListForm';
  brand: SchemaPublicBrand;
  /** Captcha widget to render on the form (NONE = no widget). */
  captchaProvider: SchemaCaptchaProvider;
  /** Public site key for the captcha widget. */
  captchaSiteKey: Maybe<Scalars['String']['output']>;
  customFields: Array<SchemaCustomField>;
  doubleOptIn: Scalars['Boolean']['output'];
  gdprEnabled: Scalars['Boolean']['output'];
  listName: Scalars['String']['output'];
  marketingPermission: Maybe<Scalars['String']['output']>;
  whatToExpect: Maybe<Scalars['String']['output']>;
};

export type SchemaPublicSubscribeInput = {
  /** Token from the reCAPTCHA or Turnstile widget. */
  captchaToken?: InputMaybe<Scalars['String']['input']>;
  customFields?: InputMaybe<Array<SchemaCustomFieldValueInput>>;
  email: Scalars['String']['input'];
  gdprConsent?: InputMaybe<Scalars['Boolean']['input']>;
  listToken: Scalars['ListId']['input'];
  name?: InputMaybe<Scalars['String']['input']>;
  referrer?: InputMaybe<Scalars['String']['input']>;
  /** Honeypot; must be empty. */
  website?: InputMaybe<Scalars['String']['input']>;
};

export type SchemaQuery = {
  __typename?: 'Query';
  /**
   * Recipient estimate for a campaign audience (deduplicated, active only,
   * suppression applied).
   */
  audienceSize: Scalars['Int']['output'];
  autoresponder: Maybe<SchemaAutoresponder>;
  autoresponderEmail: Maybe<SchemaAutoresponderEmail>;
  brand: Maybe<SchemaBrand>;
  brands: SchemaBrandConnection;
  campaign: Maybe<SchemaCampaign>;
  /** Check every link in the campaign HTML. */
  checkCampaignLinks: Array<SchemaLinkCheck>;
  /** Compile MJML to HTML with mrml. Used by the Templatical render provider. */
  compileMjml: Scalars['String']['output'];
  /**
   * One version (Templatical `versionHistory.get`); null when it doesn't
   * exist or isn't the caller's.
   */
  contentVersion: Maybe<SchemaContentVersion>;
  /** A form by id; null when it does not exist or is not visible. */
  form: Maybe<SchemaForm>;
  importJob: Maybe<SchemaImportJob>;
  list: Maybe<SchemaList>;
  /** Null when not authenticated (never errors). */
  me: Maybe<SchemaMe>;
  /**
   * Plain-text version of an HTML email body (what's sent as the
   * text/plain part when no custom text is written).
   */
  plainTextFromHtml: Scalars['String']['output'];
  preferences: Maybe<SchemaPreferences>;
  publicListForm: Maybe<SchemaPublicListForm>;
  /** Render editor content for a recipient (Templatical `resolvePreview`). */
  renderPreview: SchemaRenderedPreview;
  /** Global search for the command palette. */
  search: Array<SchemaSearchHit>;
  segment: Maybe<SchemaSegment>;
  sessions: SchemaSessionConnection;
  subscriber: Maybe<SchemaSubscriber>;
  template: Maybe<SchemaTemplate>;
  unsubscribePreview: Maybe<SchemaUnsubscribePreview>;
};


export type SchemaQueryAudienceSizeArgs = {
  audience: SchemaAudienceInput;
  brandId: Scalars['BrandId']['input'];
};


export type SchemaQueryAutoresponderArgs = {
  id: Scalars['AutoresponderId']['input'];
};


export type SchemaQueryAutoresponderEmailArgs = {
  id: Scalars['AresEmailId']['input'];
};


export type SchemaQueryBrandArgs = {
  id: Scalars['BrandId']['input'];
};


export type SchemaQueryBrandsArgs = {
  after: InputMaybe<Scalars['String']['input']>;
  before: InputMaybe<Scalars['String']['input']>;
  first: InputMaybe<Scalars['Int']['input']>;
  last: InputMaybe<Scalars['Int']['input']>;
  search: InputMaybe<Scalars['String']['input']>;
};


export type SchemaQueryCampaignArgs = {
  id: Scalars['CampaignId']['input'];
};


export type SchemaQueryCheckCampaignLinksArgs = {
  id: Scalars['CampaignId']['input'];
};


export type SchemaQueryCompileMjmlArgs = {
  mjml: Scalars['String']['input'];
};


export type SchemaQueryContentVersionArgs = {
  id: Scalars['ContentVersionId']['input'];
};


export type SchemaQueryFormArgs = {
  id: Scalars['FormId']['input'];
};


export type SchemaQueryImportJobArgs = {
  id: Scalars['ImportJobId']['input'];
};


export type SchemaQueryListArgs = {
  id: Scalars['ListId']['input'];
};


export type SchemaQueryPlainTextFromHtmlArgs = {
  html: Scalars['String']['input'];
};


export type SchemaQueryPreferencesArgs = {
  listToken: Scalars['ListId']['input'];
  subscriberToken: Scalars['SubscriberId']['input'];
};


export type SchemaQueryPublicListFormArgs = {
  listToken: Scalars['ListId']['input'];
};


export type SchemaQueryRenderPreviewArgs = {
  input: SchemaRenderPreviewInput;
};


export type SchemaQuerySearchArgs = {
  first?: InputMaybe<Scalars['Int']['input']>;
  query: Scalars['String']['input'];
};


export type SchemaQuerySegmentArgs = {
  id: Scalars['SegmentId']['input'];
};


export type SchemaQuerySessionsArgs = {
  after: InputMaybe<Scalars['String']['input']>;
  before: InputMaybe<Scalars['String']['input']>;
  first: InputMaybe<Scalars['Int']['input']>;
  last: InputMaybe<Scalars['Int']['input']>;
};


export type SchemaQuerySubscriberArgs = {
  id: Scalars['SubscriberId']['input'];
};


export type SchemaQueryTemplateArgs = {
  id: Scalars['TemplateId']['input'];
};


export type SchemaQueryUnsubscribePreviewArgs = {
  listToken: Scalars['ListId']['input'];
  subscriberToken: Scalars['SubscriberId']['input'];
};

export type SchemaRecipientActivity = {
  __typename?: 'RecipientActivity';
  at: Maybe<Scalars['DateTime']['output']>;
  email: Scalars['String']['output'];
  name: Maybe<Scalars['String']['output']>;
  subscriberId: Maybe<Scalars['SubscriberId']['output']>;
};

export type SchemaRecipientActivityConnection = {
  __typename?: 'RecipientActivityConnection';
  /** A list of edges. */
  edges: Array<SchemaRecipientActivityEdge>;
  /** A list of nodes. */
  nodes: Array<SchemaRecipientActivity>;
  /** Information to aid in pagination. */
  pageInfo: SchemaPageInfo;
  /** Total number of items across all pages. */
  totalCount: Scalars['Int']['output'];
};

/** An edge in a connection. */
export type SchemaRecipientActivityEdge = {
  __typename?: 'RecipientActivityEdge';
  /** A cursor for use in pagination */
  cursor: Scalars['String']['output'];
  /** The item at the end of the edge */
  node: SchemaRecipientActivity;
};

/** A subscriber's opens or clicks on one email. */
export type SchemaRecipientEngagement = {
  __typename?: 'RecipientEngagement';
  /** Number of events. */
  count: Scalars['Int']['output'];
  email: Scalars['String']['output'];
  firstAt: Maybe<Scalars['DateTime']['output']>;
  lastAt: Maybe<Scalars['DateTime']['output']>;
  name: Maybe<Scalars['String']['output']>;
  subscriberId: Scalars['SubscriberId']['output'];
};

export type SchemaRecipientEngagementConnection = {
  __typename?: 'RecipientEngagementConnection';
  /** A list of edges. */
  edges: Array<SchemaRecipientEngagementEdge>;
  /** A list of nodes. */
  nodes: Array<SchemaRecipientEngagement>;
  /** Information to aid in pagination. */
  pageInfo: SchemaPageInfo;
  /** Total number of items across all pages. */
  totalCount: Scalars['Int']['output'];
};

/** An edge in a connection. */
export type SchemaRecipientEngagementEdge = {
  __typename?: 'RecipientEngagementEdge';
  /** A cursor for use in pagination */
  cursor: Scalars['String']['output'];
  /** The item at the end of the edge */
  node: SchemaRecipientEngagement;
};

export type SchemaRenderPreviewInput = {
  brandId: Scalars['BrandId']['input'];
  /** Templatical `TemplateContent`. */
  content: Scalars['JSON']['input'];
  /**
   * The list whose fields and segments apply (and where
   * `recipientEmail` is looked up; otherwise every list of the brand).
   */
  listId?: InputMaybe<Scalars['ListId']['input']>;
  /**
   * Preview as the subscriber with this address (the test-email
   * dialog's recipient). Ignored when `subscriberId` is set.
   */
  recipientEmail?: InputMaybe<Scalars['String']['input']>;
  subject?: InputMaybe<Scalars['String']['input']>;
  /** Preview as this subscriber. */
  subscriberId?: InputMaybe<Scalars['SubscriberId']['input']>;
};

export type SchemaRenderedPreview = {
  __typename?: 'RenderedPreview';
  /**
   * The `TemplateContent` with every string rendered and blocks whose
   * display condition is false removed.
   */
  content: Scalars['JSON']['output'];
  subject: Maybe<Scalars['String']['output']>;
  /** `false` when no subscriber matched and sample data was used. */
  subscriberFound: Scalars['Boolean']['output'];
};

export type SchemaReportAudienceList = {
  __typename?: 'ReportAudienceList';
  id: Scalars['ListId']['output'];
  name: Scalars['String']['output'];
};

export type SchemaReportAudienceSegment = {
  __typename?: 'ReportAudienceSegment';
  id: Scalars['SegmentId']['output'];
  name: Scalars['String']['output'];
};

export type SchemaReportLink = {
  __typename?: 'ReportLink';
  /** Subscribers who clicked this link. */
  clickers: SchemaRecipientEngagementConnection;
  id: Scalars['LinkId']['output'];
  totalClicks: Scalars['Int']['output'];
  uniqueClicks: Scalars['Int']['output'];
  url: Scalars['String']['output'];
};


export type SchemaReportLinkClickersArgs = {
  after: InputMaybe<Scalars['String']['input']>;
  before: InputMaybe<Scalars['String']['input']>;
  first: InputMaybe<Scalars['Int']['input']>;
  includeMachine?: Scalars['Boolean']['input'];
  last: InputMaybe<Scalars['Int']['input']>;
};

export type SchemaReportLinkConnection = {
  __typename?: 'ReportLinkConnection';
  /** A list of edges. */
  edges: Array<SchemaReportLinkEdge>;
  /** A list of nodes. */
  nodes: Array<SchemaReportLink>;
  /** Information to aid in pagination. */
  pageInfo: SchemaPageInfo;
  /** Total number of items across all pages. */
  totalCount: Scalars['Int']['output'];
};

/** An edge in a connection. */
export type SchemaReportLinkEdge = {
  __typename?: 'ReportLinkEdge';
  /** A cursor for use in pagination */
  cursor: Scalars['String']['output'];
  /** The item at the end of the edge */
  node: SchemaReportLink;
};

export type SchemaRule = {
  __typename?: 'Rule';
  action: SchemaRuleAction;
  /** Optional autoresponder scope. */
  autoresponder: Maybe<SchemaAutoresponder>;
  enabled: Scalars['Boolean']['output'];
  /**
   * Optional form scope of a FORM_SUBMITTED rule. Null when unset, the
   * form is gone, or the caller cannot read forms.
   */
  form: Maybe<SchemaForm>;
  id: Scalars['RuleId']['output'];
  /** Optional list scope. */
  list: Maybe<SchemaList>;
  notificationEmail: Maybe<Scalars['String']['output']>;
  trigger: SchemaRuleTrigger;
  webhookUrl: Maybe<Scalars['String']['output']>;
};

export type SchemaRuleAction =
  /** Send a notification email. */
  | 'NOTIFY'
  /** POST JSON to a webhook URL. */
  | 'WEBHOOK';

export type SchemaRuleConnection = {
  __typename?: 'RuleConnection';
  /** A list of edges. */
  edges: Array<SchemaRuleEdge>;
  /** A list of nodes. */
  nodes: Array<SchemaRule>;
  /** Information to aid in pagination. */
  pageInfo: SchemaPageInfo;
  /** Total number of items across all pages. */
  totalCount: Scalars['Int']['output'];
};

/** An edge in a connection. */
export type SchemaRuleEdge = {
  __typename?: 'RuleEdge';
  /** A cursor for use in pagination */
  cursor: Scalars['String']['output'];
  /** The item at the end of the edge */
  node: SchemaRule;
};

export type SchemaRuleInput = {
  action: SchemaRuleAction;
  autoresponderId?: InputMaybe<Scalars['AutoresponderId']['input']>;
  /**
   * Limit a FORM_SUBMITTED rule to one form of the brand. Any other
   * trigger fails with VALIDATION on `formId`.
   */
  formId?: InputMaybe<Scalars['FormId']['input']>;
  listId?: InputMaybe<Scalars['ListId']['input']>;
  notificationEmail?: InputMaybe<Scalars['String']['input']>;
  trigger: SchemaRuleTrigger;
  webhookUrl?: InputMaybe<Scalars['String']['input']>;
};

export type SchemaRuleTrigger =
  | 'CAMPAIGN_SENDING'
  | 'CAMPAIGN_SENT'
  /**
   * A form of the brand stored a new submission. Creating or saving such
   * a rule needs `forms:read`.
   */
  | 'FORM_SUBMITTED'
  | 'SUBSCRIBE'
  | 'UNSUBSCRIBE';

export type SchemaScheduleCampaignInput = {
  audience: SchemaAudienceInput;
  sendAt: Scalars['DateTime']['input'];
  /** IANA timezone the user picked, kept for display. */
  timezone: Scalars['String']['input'];
};

/**
 * A permission: an area with read or write access, or
 * `CAMPAIGNS_SEND` (send / schedule / stop campaigns). Account
 * owners hold every scope.
 */
export type SchemaScope =
  | 'AUTORESPONDERS_READ'
  | 'AUTORESPONDERS_WRITE'
  | 'BRANDS_READ'
  | 'BRANDS_WRITE'
  | 'CAMPAIGNS_READ'
  | 'CAMPAIGNS_SEND'
  | 'CAMPAIGNS_WRITE'
  | 'DELIVERABILITY_READ'
  | 'DELIVERABILITY_WRITE'
  | 'FORMS_READ'
  | 'FORMS_WRITE'
  | 'LISTS_READ'
  | 'LISTS_WRITE'
  | 'MEDIA_READ'
  | 'MEDIA_WRITE'
  | 'REPORTS_READ'
  | 'REPORTS_WRITE'
  | 'RULES_READ'
  | 'RULES_WRITE'
  | 'SEGMENTS_READ'
  | 'SEGMENTS_WRITE'
  | 'SUBSCRIBERS_READ'
  | 'SUBSCRIBERS_WRITE'
  | 'TEAM_READ'
  | 'TEAM_WRITE'
  | 'TEMPLATES_READ'
  | 'TEMPLATES_WRITE';

export type SchemaScoreFactor = {
  __typename?: 'ScoreFactor';
  /** Signed points this factor adds to (or removes from) the score. */
  impact: Scalars['Float']['output'];
  label: Scalars['String']['output'];
  /** The underlying rate, 0..1. */
  value: Scalars['Float']['output'];
};

export type SchemaSearchHit = {
  __typename?: 'SearchHit';
  brandId: Scalars['BrandId']['output'];
  /** Opaque id of the hit (type depends on kind). */
  id: Scalars['String']['output'];
  kind: SchemaSearchHitKind;
  /** For SUBSCRIBER hits: the list they belong to. */
  listId: Maybe<Scalars['ListId']['output']>;
  subtitle: Maybe<Scalars['String']['output']>;
  title: Scalars['String']['output'];
};

export type SchemaSearchHitKind =
  | 'BRAND'
  | 'CAMPAIGN'
  | 'LIST'
  | 'SEGMENT'
  | 'SUBSCRIBER'
  | 'TEMPLATE';

export type SchemaSegment = {
  __typename?: 'Segment';
  availableFields: Array<SchemaSegmentField>;
  conditions: SchemaSegmentConditionConnection;
  id: Scalars['SegmentId']['output'];
  list: SchemaList;
  name: Scalars['String']['output'];
  /** Live count of matching subscribers. */
  subscriberCount: Scalars['Int']['output'];
  updatedAt: Maybe<Scalars['DateTime']['output']>;
};


export type SchemaSegmentConditionsArgs = {
  after: InputMaybe<Scalars['String']['input']>;
  before: InputMaybe<Scalars['String']['input']>;
  first: InputMaybe<Scalars['Int']['input']>;
  last: InputMaybe<Scalars['Int']['input']>;
};

export type SchemaSegmentCondition = {
  __typename?: 'SegmentCondition';
  comparison: SchemaConditionComparison;
  field: Scalars['String']['output'];
  /** Conditions inside a group are AND-ed; groups are OR-ed. */
  groupIndex: Scalars['Int']['output'];
  id: Scalars['SegmentConditionId']['output'];
  value: Maybe<Scalars['String']['output']>;
};

export type SchemaSegmentConditionConnection = {
  __typename?: 'SegmentConditionConnection';
  /** A list of edges. */
  edges: Array<SchemaSegmentConditionEdge>;
  /** A list of nodes. */
  nodes: Array<SchemaSegmentCondition>;
  /** Information to aid in pagination. */
  pageInfo: SchemaPageInfo;
  /** Total number of items across all pages. */
  totalCount: Scalars['Int']['output'];
};

/** An edge in a connection. */
export type SchemaSegmentConditionEdge = {
  __typename?: 'SegmentConditionEdge';
  /** A cursor for use in pagination */
  cursor: Scalars['String']['output'];
  /** The item at the end of the edge */
  node: SchemaSegmentCondition;
};

export type SchemaSegmentConditionInput = {
  comparison: SchemaConditionComparison;
  field: Scalars['String']['input'];
  value?: InputMaybe<Scalars['String']['input']>;
};

export type SchemaSegmentConnection = {
  __typename?: 'SegmentConnection';
  /** A list of edges. */
  edges: Array<SchemaSegmentEdge>;
  /** A list of nodes. */
  nodes: Array<SchemaSegment>;
  /** Information to aid in pagination. */
  pageInfo: SchemaPageInfo;
  /** Total number of items across all pages. */
  totalCount: Scalars['Int']['output'];
};

/** An edge in a connection. */
export type SchemaSegmentEdge = {
  __typename?: 'SegmentEdge';
  /** A cursor for use in pagination */
  cursor: Scalars['String']['output'];
  /** The item at the end of the edge */
  node: SchemaSegment;
};

export type SchemaSegmentField = {
  __typename?: 'SegmentField';
  custom: Scalars['Boolean']['output'];
  /** Built-in column key (email, name, country, ip, referrer, gdpr, timestamp, join_date, last_campaign, last_ares, added_via) or a custom field name. */
  key: Scalars['String']['output'];
  kind: SchemaSegmentFieldKind;
  label: Scalars['String']['output'];
};

export type SchemaSegmentFieldKind =
  | 'DATE'
  | 'NUMBER'
  | 'TEXT';

export type SchemaSegmentGroupInput = {
  conditions: Array<SchemaSegmentConditionInput>;
};

/** How the brand's campaigns and autoresponders are sent. */
export type SchemaSendMethod =
  /** Amazon SES v2 API with the account's SES credentials. */
  | 'SES_API'
  | 'SMTP';

export type SchemaSendTestEmailInput = {
  aresEmailId?: InputMaybe<Scalars['AresEmailId']['input']>;
  brandId: Scalars['BrandId']['input'];
  /** When set, attachments and from/reply-to come from the campaign. */
  campaignId?: InputMaybe<Scalars['CampaignId']['input']>;
  /** Defaults to `BOTH`. */
  format?: SchemaEmailFormat;
  fromEmail?: InputMaybe<Scalars['String']['input']>;
  fromName?: InputMaybe<Scalars['String']['input']>;
  html?: Scalars['String']['input'];
  /** Personalize with this list's custom fields/sample subscriber. */
  listId?: InputMaybe<Scalars['ListId']['input']>;
  plainText?: InputMaybe<Scalars['String']['input']>;
  /** Max 5 recipients; validated server-side. */
  recipients: Array<Scalars['String']['input']>;
  replyTo?: InputMaybe<Scalars['String']['input']>;
  subject: Scalars['String']['input'];
};

export type SchemaSesCredentialsInput = {
  /** Empty keeps the stored key ID. */
  accessKey?: InputMaybe<Scalars['String']['input']>;
  /** Remove the stored keys (the key fields are ignored). */
  clearKeys?: Scalars['Boolean']['input'];
  endpoint?: InputMaybe<Scalars['String']['input']>;
  /** Empty keeps the stored secret. */
  secretKey?: InputMaybe<Scalars['String']['input']>;
};

export type SchemaSesIdentityStatus =
  | 'FAILED'
  | 'NOT_CONFIGURED'
  | 'PENDING'
  | 'SUCCESS'
  | 'TEMPORARY_FAILURE';

export type SchemaSesSendQuota = {
  __typename?: 'SesSendQuota';
  max24HourSend: Scalars['Float']['output'];
  maxSendRate: Scalars['Float']['output'];
  sentLast24Hours: Scalars['Float']['output'];
};

export type SchemaSesSettings = {
  __typename?: 'SesSettings';
  accessKeyConfigured: Scalars['Boolean']['output'];
  endpoint: Maybe<Scalars['String']['output']>;
  /**
   * An access key ID or a secret is stored (removable), even if the pair
   * is incomplete.
   */
  keysStored: Scalars['Boolean']['output'];
  region: Maybe<Scalars['String']['output']>;
  /** Live quota from SES (null when not configured or unreachable). */
  sendQuota: Maybe<SchemaSesSendQuota>;
};

export type SchemaSesSetupState =
  | 'ACTIVE'
  /** AWS returned an error (see `error`). */
  | 'ERROR'
  /** Partially configured; run `setupSesEvents` again. */
  | 'INCOMPLETE'
  /** No Amazon SES credentials in account settings. */
  | 'MISSING_CREDENTIALS'
  | 'NOT_CONFIGURED'
  /** Waiting for SNS to confirm the webhook subscription. */
  | 'PENDING_CONFIRMATION';

/** SES event publishing setup of a brand. */
export type SchemaSesSetupStatus = {
  __typename?: 'SesSetupStatus';
  configurationSet: Maybe<Scalars['String']['output']>;
  error: Maybe<Scalars['String']['output']>;
  /**
   * Published SES event types (BOUNCE, COMPLAINT, DELIVERY, REJECT,
   * RENDERING_FAILURE).
   */
  eventTypes: Array<Scalars['String']['output']>;
  state: SchemaSesSetupState;
  subscriptionConfirmed: Scalars['Boolean']['output'];
  topicArn: Maybe<Scalars['String']['output']>;
  /** Endpoint SNS posts events to (`{APP_URL}/webhooks/sns/events`). */
  webhookUrl: Scalars['String']['output'];
};

export type SchemaSession = {
  __typename?: 'Session';
  createdAt: Scalars['DateTime']['output'];
  current: Scalars['Boolean']['output'];
  expiresAt: Scalars['DateTime']['output'];
  /** Opaque session id (a hash; not usable as a credential). */
  id: Scalars['SessionId']['output'];
  ip: Maybe<Scalars['String']['output']>;
  lastSeenAt: Scalars['DateTime']['output'];
  userAgent: Maybe<Scalars['String']['output']>;
};

export type SchemaSessionConnection = {
  __typename?: 'SessionConnection';
  /** A list of edges. */
  edges: Array<SchemaSessionEdge>;
  /** A list of nodes. */
  nodes: Array<SchemaSession>;
  /** Information to aid in pagination. */
  pageInfo: SchemaPageInfo;
  /** Total number of items across all pages. */
  totalCount: Scalars['Int']['output'];
};

/** An edge in a connection. */
export type SchemaSessionEdge = {
  __typename?: 'SessionEdge';
  /** A cursor for use in pagination */
  cursor: Scalars['String']['output'];
  /** The item at the end of the edge */
  node: SchemaSession;
};

export type SchemaSmtpInput = {
  host?: InputMaybe<Scalars['String']['input']>;
  /** Omit to keep the stored password; empty string clears it. */
  password?: InputMaybe<Scalars['String']['input']>;
  port?: InputMaybe<Scalars['Int']['input']>;
  security?: InputMaybe<SchemaSmtpSecurity>;
  username?: InputMaybe<Scalars['String']['input']>;
};

export type SchemaSmtpSecurity =
  | 'NONE'
  | 'SSL'
  | 'TLS';

export type SchemaSmtpSettings = {
  __typename?: 'SmtpSettings';
  host: Maybe<Scalars['String']['output']>;
  /** Never returned; true when a password is stored. */
  passwordSet: Scalars['Boolean']['output'];
  port: Maybe<Scalars['Int']['output']>;
  security: SchemaSmtpSecurity;
  username: Maybe<Scalars['String']['output']>;
};

export type SchemaStartImportInput = {
  file: Scalars['Upload']['input'];
  /** First row is a header (email,name,custom...). */
  hasHeader?: InputMaybe<Scalars['Boolean']['input']>;
  listId: Scalars['ListId']['input'];
  mode: SchemaImportMode;
};

/**
 * A submission, posted by a server on the submitter's behalf with an API
 * key.
 */
export type SchemaSubmitFormInput = {
  /**
   * The submitter's IP address, used for the country and stored under the
   * install's IP storage policy.
   */
  clientIp?: InputMaybe<Scalars['String']['input']>;
  /** The consent the submitter gave; `processing` must be true. */
  consent: SchemaFormConsentInput;
  /**
   * The submitter's email; trimmed and lowercased. At most 100 characters
   * when the submission subscribes them, 254 otherwise.
   */
  email: Scalars['String']['input'];
  /**
   * JSON object of field name → value. Unknown names, missing required
   * fields and values of the wrong type fail with VALIDATION and
   * `extensions.field = "fields.<name>"`.
   */
  fields?: InputMaybe<Scalars['JSON']['input']>;
  /** The form to submit to. */
  formId: Scalars['FormId']['input'];
  /**
   * Unique per form (at most 128 characters). A retry with the same key
   * returns the stored submission without storing or subscribing again.
   */
  idempotencyKey?: InputMaybe<Scalars['String']['input']>;
  /**
   * Language tag such as `en` or `pt-BR` (at most 35 characters). Copied
   * to the list's `locale` Text field when it has one.
   */
  locale?: InputMaybe<Scalars['String']['input']>;
  /** Free-text message (at most 5000 characters). */
  message?: InputMaybe<Scalars['String']['input']>;
  /** At most 150 characters; also set on the subscriber, cut to 100. */
  name?: InputMaybe<Scalars['String']['input']>;
  /** Page, referrer and UTM parameters of the submission. */
  source?: InputMaybe<SchemaFormSourceInput>;
};

/** Result of `submitForm`. */
export type SchemaSubmitFormResult = {
  __typename?: 'SubmitFormResult';
  /**
   * Result of subscribing the submitter; null when the form's mode did
   * not subscribe them, or on a retry while the first attempt is still
   * subscribing them.
   */
  outcome: Maybe<SchemaSubscribeOutcome>;
  /** The stored submission (the original one on an idempotent retry). */
  submission: SchemaFormSubmission;
};

/** Result of subscribing an email address to a list. */
export type SchemaSubscribeOutcome =
  /** Already a confirmed subscriber; nothing was sent. */
  | 'ALREADY_SUBSCRIBED'
  /** The address has hard-bounced; not subscribed. */
  | 'BOUNCED'
  /** The list uses double opt-in; a confirmation email was sent. */
  | 'CONFIRMATION_SENT'
  /** The list does not exist. */
  | 'INVALID_LIST'
  /** Subscribed and confirmed. */
  | 'SUBSCRIBED'
  /**
   * On the brand's suppression list, a blocked domain, or a past
   * complaint; not subscribed.
   */
  | 'SUPPRESSED'
  /**
   * The person had unsubscribed from the list and gave no marketing
   * consent, so they were not resubscribed.
   */
  | 'UNSUBSCRIBED';

export type SchemaSubscribeResult = {
  __typename?: 'SubscribeResult';
  outcome: SchemaSubscribeOutcome;
  /** List-configured redirect for this outcome, if any. */
  redirectUrl: Maybe<Scalars['String']['output']>;
};

export type SchemaSubscriber = {
  __typename?: 'Subscriber';
  country: Maybe<Scalars['String']['output']>;
  customFields: Array<SchemaCustomFieldValue>;
  email: Scalars['String']['output'];
  gdprConsent: Scalars['Boolean']['output'];
  id: Scalars['SubscriberId']['output'];
  ip: Maybe<Scalars['String']['output']>;
  joinedAt: Maybe<Scalars['DateTime']['output']>;
  list: SchemaList;
  name: Maybe<Scalars['String']['output']>;
  notes: Maybe<Scalars['String']['output']>;
  referrer: Maybe<Scalars['String']['output']>;
  softBounceCount: Scalars['Int']['output'];
  source: SchemaSubscriberSource;
  status: SchemaSubscriberStatus;
  updatedAt: Maybe<Scalars['DateTime']['output']>;
};

export type SchemaSubscriberConflict = {
  __typename?: 'SubscriberConflict';
  email: Scalars['String']['output'];
  listCount: Scalars['Int']['output'];
  listNames: Array<Scalars['String']['output']>;
};

export type SchemaSubscriberConflictConnection = {
  __typename?: 'SubscriberConflictConnection';
  /** A list of edges. */
  edges: Array<SchemaSubscriberConflictEdge>;
  /** A list of nodes. */
  nodes: Array<SchemaSubscriberConflict>;
  /** Information to aid in pagination. */
  pageInfo: SchemaPageInfo;
  /** Total number of items across all pages. */
  totalCount: Scalars['Int']['output'];
};

/** An edge in a connection. */
export type SchemaSubscriberConflictEdge = {
  __typename?: 'SubscriberConflictEdge';
  /** A cursor for use in pagination */
  cursor: Scalars['String']['output'];
  /** The item at the end of the edge */
  node: SchemaSubscriberConflict;
};

export type SchemaSubscriberConnection = {
  __typename?: 'SubscriberConnection';
  /** A list of edges. */
  edges: Array<SchemaSubscriberEdge>;
  /** A list of nodes. */
  nodes: Array<SchemaSubscriber>;
  /** Information to aid in pagination. */
  pageInfo: SchemaPageInfo;
  /** Total number of items across all pages. */
  totalCount: Scalars['Int']['output'];
};

/** An edge in a connection. */
export type SchemaSubscriberEdge = {
  __typename?: 'SubscriberEdge';
  /** A cursor for use in pagination */
  cursor: Scalars['String']['output'];
  /** The item at the end of the edge */
  node: SchemaSubscriber;
};

export type SchemaSubscriberSource =
  | 'API'
  | 'APP'
  | 'FORM'
  | 'IMPORT'
  | 'UNKNOWN';

export type SchemaSubscriberStatus =
  | 'BOUNCED'
  | 'COMPLAINED'
  | 'SOFT_BOUNCED'
  | 'SUBSCRIBED'
  | 'UNCONFIRMED'
  | 'UNSUBSCRIBED';

export type SchemaSubscriberStatusFilter =
  | 'ACTIVE'
  | 'ALL'
  | 'BOUNCED'
  | 'COMPLAINED'
  | 'UNCONFIRMED'
  | 'UNSUBSCRIBED';

export type SchemaSubscription = {
  __typename?: 'Subscription';
  /** Live send progress; completes when the campaign reaches SENT or STOPPED. */
  campaignProgress: SchemaCampaignProgress;
};


export type SchemaSubscriptionCampaignProgressArgs = {
  id: Scalars['CampaignId']['input'];
};

export type SchemaSuppression = {
  __typename?: 'Suppression';
  blockAttempts: Scalars['Int']['output'];
  createdAt: Maybe<Scalars['DateTime']['output']>;
  email: Scalars['String']['output'];
  id: Scalars['SuppressionId']['output'];
};

export type SchemaSuppressionConnection = {
  __typename?: 'SuppressionConnection';
  /** A list of edges. */
  edges: Array<SchemaSuppressionEdge>;
  /** A list of nodes. */
  nodes: Array<SchemaSuppression>;
  /** Information to aid in pagination. */
  pageInfo: SchemaPageInfo;
  /** Total number of items across all pages. */
  totalCount: Scalars['Int']['output'];
};

/** An edge in a connection. */
export type SchemaSuppressionEdge = {
  __typename?: 'SuppressionEdge';
  /** A cursor for use in pagination */
  cursor: Scalars['String']['output'];
  /** The item at the end of the edge */
  node: SchemaSuppression;
};

export type SchemaTeamMember = {
  __typename?: 'TeamMember';
  /** Null = every brand of the account. */
  brandIds: Maybe<Array<Scalars['BrandId']['output']>>;
  /** Null = every brand of the account (brands you can't see are omitted). */
  brands: Maybe<Array<SchemaBrand>>;
  email: Scalars['String']['output'];
  id: Scalars['UserId']['output'];
  name: Maybe<Scalars['String']['output']>;
  scopes: Array<SchemaScope>;
  twoFactorEnabled: Scalars['Boolean']['output'];
};

export type SchemaTeamMemberConnection = {
  __typename?: 'TeamMemberConnection';
  /** A list of edges. */
  edges: Array<SchemaTeamMemberEdge>;
  /** A list of nodes. */
  nodes: Array<SchemaTeamMember>;
  /** Information to aid in pagination. */
  pageInfo: SchemaPageInfo;
  /** Total number of items across all pages. */
  totalCount: Scalars['Int']['output'];
};

/** An edge in a connection. */
export type SchemaTeamMemberEdge = {
  __typename?: 'TeamMemberEdge';
  /** A cursor for use in pagination */
  cursor: Scalars['String']['output'];
  /** The item at the end of the edge */
  node: SchemaTeamMember;
};

export type SchemaTeamMemberInput = {
  /** Null = every brand of the account (owners only). */
  brandIds?: InputMaybe<Array<Scalars['BrandId']['input']>>;
  email: Scalars['String']['input'];
  name?: InputMaybe<Scalars['String']['input']>;
  password: Scalars['String']['input'];
  /** Only scopes you hold yourself. */
  scopes: Array<SchemaScope>;
};

export type SchemaTemplate = {
  __typename?: 'Template';
  brand: SchemaBrand;
  /** Which body parts are sent. */
  format: SchemaEmailFormat;
  fromEmail: Maybe<Scalars['String']['output']>;
  fromName: Maybe<Scalars['String']['output']>;
  html: Maybe<Scalars['String']['output']>;
  id: Scalars['TemplateId']['output'];
  name: Scalars['String']['output'];
  plainText: Maybe<Scalars['String']['output']>;
  /** Rendered HTML preview (authenticated GET). */
  previewUrl: Scalars['String']['output'];
  replyTo: Maybe<Scalars['String']['output']>;
  templateJson: Maybe<Scalars['JSON']['output']>;
  updatedAt: Maybe<Scalars['DateTime']['output']>;
  /** Version history, newest first. */
  versions: SchemaContentVersionConnection;
};


export type SchemaTemplateVersionsArgs = {
  after: InputMaybe<Scalars['String']['input']>;
  before: InputMaybe<Scalars['String']['input']>;
  first: InputMaybe<Scalars['Int']['input']>;
  last: InputMaybe<Scalars['Int']['input']>;
};

export type SchemaTemplateConnection = {
  __typename?: 'TemplateConnection';
  /** A list of edges. */
  edges: Array<SchemaTemplateEdge>;
  /** A list of nodes. */
  nodes: Array<SchemaTemplate>;
  /** Information to aid in pagination. */
  pageInfo: SchemaPageInfo;
  /** Total number of items across all pages. */
  totalCount: Scalars['Int']['output'];
};

/** An edge in a connection. */
export type SchemaTemplateEdge = {
  __typename?: 'TemplateEdge';
  /** A cursor for use in pagination */
  cursor: Scalars['String']['output'];
  /** The item at the end of the edge */
  node: SchemaTemplate;
};

export type SchemaTimelineBucket =
  | 'DAY'
  | 'HOUR';

export type SchemaTimelinePoint = {
  __typename?: 'TimelinePoint';
  at: Scalars['DateTime']['output'];
  clicks: Scalars['Int']['output'];
  opens: Scalars['Int']['output'];
};

export type SchemaTotpEnrollment = {
  __typename?: 'TotpEnrollment';
  /** otpauth:// URL. */
  otpauthUrl: Scalars['String']['output'];
  /** QR code as an SVG string (server-rendered). */
  qrSvg: Scalars['String']['output'];
  /** Base32 secret for manual entry. */
  secret: Scalars['String']['output'];
};

export type SchemaUnsubscribePreview = {
  __typename?: 'UnsubscribePreview';
  alreadyUnsubscribed: Scalars['Boolean']['output'];
  /** Unsubscribing removes the address from every list of the brand. */
  appliesToAllLists: Scalars['Boolean']['output'];
  brand: SchemaPublicBrand;
  /** Masked, e.g. j***@example.com */
  emailMasked: Scalars['String']['output'];
  listName: Scalars['String']['output'];
};

export type SchemaUnsubscribeResult = {
  __typename?: 'UnsubscribeResult';
  ok: Scalars['Boolean']['output'];
  redirectUrl: Maybe<Scalars['String']['output']>;
};

export type SchemaUpdateCampaignInput = {
  fromEmail: Scalars['String']['input'];
  fromName: Scalars['String']['input'];
  label?: InputMaybe<Scalars['String']['input']>;
  queryString?: InputMaybe<Scalars['String']['input']>;
  replyTo: Scalars['String']['input'];
  subject: Scalars['String']['input'];
  title: Scalars['String']['input'];
  trackClicks: Scalars['Boolean']['input'];
  trackOpens: Scalars['Boolean']['input'];
};

export type SchemaUpdateListInput = {
  alreadySubscribedUrl?: InputMaybe<Scalars['String']['input']>;
  confirmUrl?: InputMaybe<Scalars['String']['input']>;
  confirmationEmail: SchemaListEmailSettingsInput;
  doubleOptIn: Scalars['Boolean']['input'];
  gdprEnabled: Scalars['Boolean']['input'];
  goodbyeEmail: SchemaListEmailSettingsInput;
  marketingPermission?: InputMaybe<Scalars['String']['input']>;
  name: Scalars['String']['input'];
  noConsentUrl?: InputMaybe<Scalars['String']['input']>;
  reconsentSuccessUrl?: InputMaybe<Scalars['String']['input']>;
  subscribedUrl?: InputMaybe<Scalars['String']['input']>;
  thankYouEmail: SchemaListEmailSettingsInput;
  unsubscribeConfirm: Scalars['Boolean']['input'];
  unsubscribeFromAllLists: Scalars['Boolean']['input'];
  unsubscribedUrl?: InputMaybe<Scalars['String']['input']>;
  whatToExpect?: InputMaybe<Scalars['String']['input']>;
};

export type SchemaUpdateProfileInput = {
  company?: InputMaybe<Scalars['String']['input']>;
  /**
   * Required when `email` changes (VALIDATION on `currentPassword`
   * otherwise).
   */
  currentPassword?: InputMaybe<Scalars['String']['input']>;
  email: Scalars['String']['input'];
  language?: InputMaybe<Scalars['String']['input']>;
  name?: InputMaybe<Scalars['String']['input']>;
  sendRate?: InputMaybe<Scalars['Int']['input']>;
  strictDelete?: InputMaybe<Scalars['Boolean']['input']>;
  timezone?: InputMaybe<Scalars['String']['input']>;
};

export type SchemaUpdateSegmentInput = {
  /** Replaces all conditions atomically. Groups are OR-ed; conditions in a group AND-ed. */
  groups: Array<SchemaSegmentGroupInput>;
  name: Scalars['String']['input'];
};

export type SchemaUpdateSubscriberInput = {
  customFields?: InputMaybe<Array<SchemaCustomFieldValueInput>>;
  email: Scalars['String']['input'];
  name?: InputMaybe<Scalars['String']['input']>;
  notes?: InputMaybe<Scalars['String']['input']>;
};

export type SchemaUpdateTeamMemberInput = {
  /** Null = every brand of the account (owners only). */
  brandIds?: InputMaybe<Array<Scalars['BrandId']['input']>>;
  /** Omit to keep the name. */
  name?: InputMaybe<Scalars['String']['input']>;
  scopes: Array<SchemaScope>;
};

export type SchemaUpdateTemplateInput = {
  fromEmail?: InputMaybe<Scalars['String']['input']>;
  fromName?: InputMaybe<Scalars['String']['input']>;
  name: Scalars['String']['input'];
  replyTo?: InputMaybe<Scalars['String']['input']>;
};

export type SchemaUserKind =
  /** Main account owner: every brand and scope. */
  | 'OWNER'
  /** Team member: the brands and scopes the owner granted. */
  | 'TEAM_MEMBER';

/** Internal type. DO NOT USE DIRECTLY. */
type Exact<T extends { [key: string]: unknown }> = { [K in keyof T]: T[K] };
/** Internal type. DO NOT USE DIRECTLY. */
export type Incremental<T> = T | { [P in keyof T]?: P extends ' $fragmentName' | '__typename' ? T[P] : never };
export type AddSubscriberInput = {
  customFields?: Array<CustomFieldValueInput> | null | undefined;
  email: string;
  gdprConsent?: boolean | null | undefined;
  name?: string | null | undefined;
  notes?: string | null | undefined;
};

export type ApiKeyInput = {
  /** Null = every brand you can access (now and later). */
  brandIds?: Array<string> | null | undefined;
  /** Null = never expires. */
  expiresAt?: string | null | undefined;
  name: string;
  /** At least one; only scopes you hold yourself. */
  scopes: Array<Scope>;
};

export type AudienceInput = {
  excludedListIds?: Array<string> | null | undefined;
  excludedSegmentIds?: Array<string> | null | undefined;
  listIds: Array<string>;
  segmentIds?: Array<string> | null | undefined;
};

export type AutoresponderEmailInput = {
  content?: EmailContentInput | null | undefined;
  delayAmount: number;
  delayUnit: DelayUnit;
  excludedSegmentIds?: Array<string> | null | undefined;
  fromEmail?: string | null | undefined;
  fromName?: string | null | undefined;
  replyTo?: string | null | undefined;
  segmentIds?: Array<string> | null | undefined;
  subject: string;
  timezone?: string | null | undefined;
  trackClicks: boolean;
  trackOpens: boolean;
};

export type AutoresponderType =
  /** Sent relative to a DATE custom field (e.g. birthday). */
  | 'CUSTOM_FIELD_DATE'
  /** Sent relative to the subscribe date. */
  | 'SIGNUP';

export type BounceKind =
  | 'HARD'
  | 'SOFT';

export type BrandInput = {
  /**
   * Monthly quota. Omit to keep the stored value (unlimited for new
   * brands); null or -1 = unlimited. Changing it needs the account owner.
   */
  allocatedQuota?: number | null | undefined;
  allowedAttachments?: string | null | undefined;
  /** Signup captcha provider; omit to keep the current one. */
  captchaProvider?: CaptchaProvider | null | undefined;
  /** Secret key for the selected provider. Omit to keep; "" clears. */
  captchaSecretKey?: string | null | undefined;
  /** Site key for the selected captcha provider. */
  captchaSiteKey?: string | null | undefined;
  customDomain?: string | null | undefined;
  customDomainEnabled?: boolean | null | undefined;
  customDomainProtocol?: string | null | undefined;
  defaultDoubleOptIn?: boolean | null | undefined;
  fromEmail?: string | null | undefined;
  fromName?: string | null | undefined;
  gdprOnly?: boolean | null | undefined;
  gdprOnlyAutoresponders?: boolean | null | undefined;
  gdprOptions?: boolean | null | undefined;
  hideListsFromPreferences?: boolean | null | undefined;
  name: string;
  queryString?: string | null | undefined;
  replyTo?: string | null | undefined;
  /**
   * Omit to keep the stored method (SMTP for new brands). Changing it
   * needs the account owner.
   */
  sendMethod?: SendMethod | null | undefined;
  smtp?: SmtpInput | null | undefined;
  testEmailPrefix?: string | null | undefined;
  trackClicks?: boolean | null | undefined;
  trackOpens?: boolean | null | undefined;
};

export type BulkSubscriberAction =
  | 'DELETE'
  | 'RESUBSCRIBE'
  | 'UNSUBSCRIBE';

export type CampaignStatus =
  | 'DRAFT'
  | 'SCHEDULED'
  | 'SENDING'
  | 'SENT'
  | 'STOPPED';

/** Signup-form spam protection. */
export type CaptchaProvider =
  /** No captcha (honeypot + rate limiting only). */
  | 'NONE'
  /** Google reCAPTCHA v2 (checkbox). */
  | 'RECAPTCHA'
  /** Cloudflare Turnstile. */
  | 'TURNSTILE';

export type ChangePasswordInput = {
  currentPassword: string;
  newPassword: string;
};

export type ConditionComparison =
  | 'CONTAINS'
  | 'ENDS_WITH'
  | 'GREATER_THAN'
  | 'IS'
  | 'IS_EMPTY'
  | 'IS_NOT'
  | 'IS_NOT_EMPTY'
  | 'LESS_THAN'
  | 'NOT_CONTAINS'
  | 'STARTS_WITH';

export type CreateAutoresponderInput = {
  customField?: string | null | undefined;
  listId: string;
  name: string;
  type: AutoresponderType;
};

export type CreateCampaignInput = {
  fromEmail: string;
  fromName: string;
  label?: string | null | undefined;
  replyTo: string;
  subject: string;
  /** Start from a template's content. */
  templateId?: string | null | undefined;
  title: string;
};

/** Exactly one owner id. */
export type CreateContentVersionInput = {
  aresEmailId?: string | null | undefined;
  campaignId?: string | null | undefined;
  /** Name of the checkpoint (≤ 200 characters). */
  label?: string | null | undefined;
  templateId?: string | null | undefined;
};

export type CreateListInput = {
  doubleOptIn?: boolean | null | undefined;
  name: string;
};

export type CreateSegmentInput = {
  listId: string;
  name: string;
};

export type CreateTemplateInput = {
  content?: EmailContentInput | null | undefined;
  name: string;
};

export type CustomFieldType =
  | 'DATE'
  | 'TEXT';

export type CustomFieldValueInput = {
  name: string;
  value?: string | null | undefined;
};

export type DelayUnit =
  | 'DAYS'
  | 'HOURS'
  | 'MINUTES'
  | 'MONTHS'
  | 'WEEKS';

export type DeviceKind =
  | 'DESKTOP'
  | 'MOBILE'
  | 'TABLET'
  | 'UNKNOWN';

/** Email body as stored by the Templatical editor: JSON + compiled HTML. */
export type EmailContentInput = {
  /** Defaults to `BOTH`. */
  format?: EmailFormat;
  /**
   * Compiled, sendable HTML. May be empty for `PLAIN` (the stored design
   * is kept).
   */
  html?: string;
  /** Text body. Null/empty under `BOTH` generates it from the HTML. */
  plainText?: string | null | undefined;
  /** Templatical TemplateContent JSON. Null for legacy HTML-only content. */
  templateJson?: unknown;
};

/** Which body parts an email is sent with. */
export type EmailFormat =
  /** HTML plus a plain-text alternative; the email app picks. */
  | 'BOTH'
  /** HTML only (`text/html`). */
  | 'HTML'
  /** Text only (`text/plain`). Opens can't be tracked. */
  | 'PLAIN';

/** A form field definition. */
export type FormFieldInput = {
  /** Help text shown with the field (at most 500 characters). */
  hint?: string | null | undefined;
  /** Type of the value. */
  kind: FormFieldKind;
  /** Human-readable label (at most 200 characters). */
  label?: string | null | undefined;
  /**
   * Key of the value in submissions: letters, digits and most
   * punctuation except `:`, `[`, `]`; unique (case-insensitive). `email`,
   * `name`, `locale` and `message` are reserved.
   */
  name: string;
  /**
   * Choices, required for SELECT, RADIO and MULTI_SELECT (1 to 100) and
   * not allowed for other kinds.
   */
  options?: Array<FormFieldOptionInput>;
  /** Placeholder shown in an empty input (at most 150 characters). */
  placeholder?: string | null | undefined;
  /**
   * Reject submissions without a value (missing, null, an empty string or
   * an empty array); a required CHECKBOX must be true.
   */
  required?: boolean;
  /**
   * Copy the value to the list's custom field of the same name when the
   * submission subscribes. The list must have that field (DATE needs a
   * Date field; every other kind a Text field).
   */
  syncToList?: boolean;
};

/** Type of a form field's value. */
export type FormFieldKind =
  /**
   * A single yes/no checkbox: a JSON boolean. A required checkbox must be
   * `true`, like HTML `required`.
   */
  | 'CHECKBOX'
  /**
   * A calendar date, sent as `YYYY-MM-DD` or a Unix epoch and stored as
   * `YYYY-MM-DD`.
   */
  | 'DATE'
  /** An email address, stored lowercased. */
  | 'EMAIL'
  /** Multi-line text (a string), at most 10000 characters. */
  | 'LONG_TEXT'
  /**
   * Any of the field's options: a JSON array of distinct option values.
   * Exported to CSV joined with `; `.
   */
  | 'MULTI_SELECT'
  /** A number (JSON number or numeric string), stored as a JSON number. */
  | 'NUMBER'
  /**
   * A phone number (a string): digits, spaces and `+-()`, 5 to 40
   * characters.
   */
  | 'PHONE'
  /**
   * One of the field's option values (exact match), shown as radio
   * buttons.
   */
  | 'RADIO'
  /** One of the field's option values (exact match), shown as a dropdown. */
  | 'SELECT'
  /** One line of text (a string), at most 2000 characters. */
  | 'TEXT'
  /** An absolute http(s) URL. */
  | 'URL';

/** A choice of a SELECT, RADIO or MULTI_SELECT field. */
export type FormFieldOptionInput = {
  /**
   * Text shown for the choice, at most 150 characters (defaults to the
   * value).
   */
  label?: string | null | undefined;
  /**
   * The value submitted and stored: at most 100 characters, unique within
   * the field (case-sensitive).
   */
  value: string;
};

/** A form's full definition (create and replace). */
export type FormInput = {
  /** At most 50 fields, in display order. */
  fields?: Array<FormFieldInput>;
  /**
   * List of the form's brand to subscribe people to. Required unless the
   * mode is NEVER. With any other mode the caller also needs
   * `subscribers:write` and `lists:read` (FORBIDDEN otherwise): binding
   * the list is what lets `submitForm` subscribe people with only
   * `forms:write`.
   */
  listId?: string | null | undefined;
  /** At most 150 characters. */
  name: string;
  /** When a submission subscribes the submitter. */
  subscribeMode: FormSubscribeMode;
};

/** When a submission subscribes the submitter to the form's list. */
export type FormSubscribeMode =
  /** Every submission subscribes the submitter. */
  | 'ALWAYS'
  /** Submissions are stored; nobody is subscribed. */
  | 'NEVER'
  /** Only submissions with `consent.marketing` subscribe. */
  | 'WITH_MARKETING_CONSENT';

export type HousekeepingAction =
  /** Remove duplicate emails within the list. */
  | 'DEDUPE'
  /** Delete unsubscribed/bounced/complained subscribers inactive for `days`. */
  | 'PURGE_INACTIVE'
  /** Delete subscribers who clicked none of the last campaigns within `days`. */
  | 'PURGE_NO_CLICKS'
  /** Delete subscribers who opened none of the last campaigns within `days`. */
  | 'PURGE_NO_OPENS'
  /** Delete unconfirmed subscribers older than `days`. */
  | 'PURGE_UNCONFIRMED';

export type ImportMode =
  /** Insert new rows, skip existing. */
  | 'ADD'
  /** Permanently delete matching rows. */
  | 'DELETE'
  /** Mark matching rows unsubscribed. */
  | 'UNSUBSCRIBE'
  /** Update name/custom fields of existing rows. */
  | 'UPDATE';

export type ImportStatus =
  | 'CANCELLED'
  | 'COMPLETED'
  | 'FAILED'
  | 'QUEUED'
  | 'RUNNING';

export type LinkCheckState =
  | 'BROKEN'
  | 'OK'
  | 'UNREACHABLE';

export type ListEmailSettingsInput = {
  body?: string | null | undefined;
  enabled: boolean;
  subject?: string | null | undefined;
};

export type LoginInput = {
  email: string;
  password: string;
  /** Extend session lifetime (30 days instead of 12 hours). */
  remember?: boolean | null | undefined;
};

export type LoginStatus =
  /** Password accepted; a short-lived pending-2FA cookie was set. Call verifyTwoFactor. */
  | 'NEEDS_TWO_FACTOR'
  /** Session cookie `mailer_session` was set. */
  | 'OK';

export type PublicSubscribeInput = {
  /** Token from the reCAPTCHA or Turnstile widget. */
  captchaToken?: string | null | undefined;
  customFields?: Array<CustomFieldValueInput> | null | undefined;
  email: string;
  gdprConsent?: boolean | null | undefined;
  listToken: string;
  name?: string | null | undefined;
  referrer?: string | null | undefined;
  /** Honeypot; must be empty. */
  website?: string | null | undefined;
};

export type RenderPreviewInput = {
  brandId: string;
  /** Templatical `TemplateContent`. */
  content: unknown;
  /**
   * The list whose fields and segments apply (and where
   * `recipientEmail` is looked up; otherwise every list of the brand).
   */
  listId?: string | null | undefined;
  /**
   * Preview as the subscriber with this address (the test-email
   * dialog's recipient). Ignored when `subscriberId` is set.
   */
  recipientEmail?: string | null | undefined;
  subject?: string | null | undefined;
  /** Preview as this subscriber. */
  subscriberId?: string | null | undefined;
};

export type RuleAction =
  /** Send a notification email. */
  | 'NOTIFY'
  /** POST JSON to a webhook URL. */
  | 'WEBHOOK';

export type RuleInput = {
  action: RuleAction;
  autoresponderId?: string | null | undefined;
  /**
   * Limit a FORM_SUBMITTED rule to one form of the brand. Any other
   * trigger fails with VALIDATION on `formId`.
   */
  formId?: string | null | undefined;
  listId?: string | null | undefined;
  notificationEmail?: string | null | undefined;
  trigger: RuleTrigger;
  webhookUrl?: string | null | undefined;
};

export type RuleTrigger =
  | 'CAMPAIGN_SENDING'
  | 'CAMPAIGN_SENT'
  /**
   * A form of the brand stored a new submission. Creating or saving such
   * a rule needs `forms:read`.
   */
  | 'FORM_SUBMITTED'
  | 'SUBSCRIBE'
  | 'UNSUBSCRIBE';

export type ScheduleCampaignInput = {
  audience: AudienceInput;
  sendAt: string;
  /** IANA timezone the user picked, kept for display. */
  timezone: string;
};

/**
 * A permission: an area with read or write access, or
 * `CAMPAIGNS_SEND` (send / schedule / stop campaigns). Account
 * owners hold every scope.
 */
export type Scope =
  | 'AUTORESPONDERS_READ'
  | 'AUTORESPONDERS_WRITE'
  | 'BRANDS_READ'
  | 'BRANDS_WRITE'
  | 'CAMPAIGNS_READ'
  | 'CAMPAIGNS_SEND'
  | 'CAMPAIGNS_WRITE'
  | 'DELIVERABILITY_READ'
  | 'DELIVERABILITY_WRITE'
  | 'FORMS_READ'
  | 'FORMS_WRITE'
  | 'LISTS_READ'
  | 'LISTS_WRITE'
  | 'MEDIA_READ'
  | 'MEDIA_WRITE'
  | 'REPORTS_READ'
  | 'REPORTS_WRITE'
  | 'RULES_READ'
  | 'RULES_WRITE'
  | 'SEGMENTS_READ'
  | 'SEGMENTS_WRITE'
  | 'SUBSCRIBERS_READ'
  | 'SUBSCRIBERS_WRITE'
  | 'TEAM_READ'
  | 'TEAM_WRITE'
  | 'TEMPLATES_READ'
  | 'TEMPLATES_WRITE';

export type SearchHitKind =
  | 'BRAND'
  | 'CAMPAIGN'
  | 'LIST'
  | 'SEGMENT'
  | 'SUBSCRIBER'
  | 'TEMPLATE';

export type SegmentConditionInput = {
  comparison: ConditionComparison;
  field: string;
  value?: string | null | undefined;
};

export type SegmentFieldKind =
  | 'DATE'
  | 'NUMBER'
  | 'TEXT';

export type SegmentGroupInput = {
  conditions: Array<SegmentConditionInput>;
};

/** How the brand's campaigns and autoresponders are sent. */
export type SendMethod =
  /** Amazon SES v2 API with the account's SES credentials. */
  | 'SES_API'
  | 'SMTP';

export type SendTestEmailInput = {
  aresEmailId?: string | null | undefined;
  brandId: string;
  /** When set, attachments and from/reply-to come from the campaign. */
  campaignId?: string | null | undefined;
  /** Defaults to `BOTH`. */
  format?: EmailFormat;
  fromEmail?: string | null | undefined;
  fromName?: string | null | undefined;
  html?: string;
  /** Personalize with this list's custom fields/sample subscriber. */
  listId?: string | null | undefined;
  plainText?: string | null | undefined;
  /** Max 5 recipients; validated server-side. */
  recipients: Array<string>;
  replyTo?: string | null | undefined;
  subject: string;
};

export type SesCredentialsInput = {
  /** Empty keeps the stored key ID. */
  accessKey?: string | null | undefined;
  /** Remove the stored keys (the key fields are ignored). */
  clearKeys?: boolean;
  endpoint?: string | null | undefined;
  /** Empty keeps the stored secret. */
  secretKey?: string | null | undefined;
};

export type SesIdentityStatus =
  | 'FAILED'
  | 'NOT_CONFIGURED'
  | 'PENDING'
  | 'SUCCESS'
  | 'TEMPORARY_FAILURE';

export type SesSetupState =
  | 'ACTIVE'
  /** AWS returned an error (see `error`). */
  | 'ERROR'
  /** Partially configured; run `setupSesEvents` again. */
  | 'INCOMPLETE'
  /** No Amazon SES credentials in account settings. */
  | 'MISSING_CREDENTIALS'
  | 'NOT_CONFIGURED'
  /** Waiting for SNS to confirm the webhook subscription. */
  | 'PENDING_CONFIRMATION';

export type SmtpInput = {
  host?: string | null | undefined;
  /** Omit to keep the stored password; empty string clears it. */
  password?: string | null | undefined;
  port?: number | null | undefined;
  security?: SmtpSecurity | null | undefined;
  username?: string | null | undefined;
};

export type SmtpSecurity =
  | 'NONE'
  | 'SSL'
  | 'TLS';

export type StartImportInput = {
  file: File;
  /** First row is a header (email,name,custom...). */
  hasHeader?: boolean | null | undefined;
  listId: string;
  mode: ImportMode;
};

/** Result of subscribing an email address to a list. */
export type SubscribeOutcome =
  /** Already a confirmed subscriber; nothing was sent. */
  | 'ALREADY_SUBSCRIBED'
  /** The address has hard-bounced; not subscribed. */
  | 'BOUNCED'
  /** The list uses double opt-in; a confirmation email was sent. */
  | 'CONFIRMATION_SENT'
  /** The list does not exist. */
  | 'INVALID_LIST'
  /** Subscribed and confirmed. */
  | 'SUBSCRIBED'
  /**
   * On the brand's suppression list, a blocked domain, or a past
   * complaint; not subscribed.
   */
  | 'SUPPRESSED'
  /**
   * The person had unsubscribed from the list and gave no marketing
   * consent, so they were not resubscribed.
   */
  | 'UNSUBSCRIBED';

export type SubscriberSource =
  | 'API'
  | 'APP'
  | 'FORM'
  | 'IMPORT'
  | 'UNKNOWN';

export type SubscriberStatus =
  | 'BOUNCED'
  | 'COMPLAINED'
  | 'SOFT_BOUNCED'
  | 'SUBSCRIBED'
  | 'UNCONFIRMED'
  | 'UNSUBSCRIBED';

export type SubscriberStatusFilter =
  | 'ACTIVE'
  | 'ALL'
  | 'BOUNCED'
  | 'COMPLAINED'
  | 'UNCONFIRMED'
  | 'UNSUBSCRIBED';

export type TeamMemberInput = {
  /** Null = every brand of the account (owners only). */
  brandIds?: Array<string> | null | undefined;
  email: string;
  name?: string | null | undefined;
  password: string;
  /** Only scopes you hold yourself. */
  scopes: Array<Scope>;
};

export type TimelineBucket =
  | 'DAY'
  | 'HOUR';

export type UpdateCampaignInput = {
  fromEmail: string;
  fromName: string;
  label?: string | null | undefined;
  queryString?: string | null | undefined;
  replyTo: string;
  subject: string;
  title: string;
  trackClicks: boolean;
  trackOpens: boolean;
};

export type UpdateListInput = {
  alreadySubscribedUrl?: string | null | undefined;
  confirmUrl?: string | null | undefined;
  confirmationEmail: ListEmailSettingsInput;
  doubleOptIn: boolean;
  gdprEnabled: boolean;
  goodbyeEmail: ListEmailSettingsInput;
  marketingPermission?: string | null | undefined;
  name: string;
  noConsentUrl?: string | null | undefined;
  reconsentSuccessUrl?: string | null | undefined;
  subscribedUrl?: string | null | undefined;
  thankYouEmail: ListEmailSettingsInput;
  unsubscribeConfirm: boolean;
  unsubscribeFromAllLists: boolean;
  unsubscribedUrl?: string | null | undefined;
  whatToExpect?: string | null | undefined;
};

export type UpdateProfileInput = {
  company?: string | null | undefined;
  /**
   * Required when `email` changes (VALIDATION on `currentPassword`
   * otherwise).
   */
  currentPassword?: string | null | undefined;
  email: string;
  language?: string | null | undefined;
  name?: string | null | undefined;
  sendRate?: number | null | undefined;
  strictDelete?: boolean | null | undefined;
  timezone?: string | null | undefined;
};

export type UpdateSegmentInput = {
  /** Replaces all conditions atomically. Groups are OR-ed; conditions in a group AND-ed. */
  groups: Array<SegmentGroupInput>;
  name: string;
};

export type UpdateSubscriberInput = {
  customFields?: Array<CustomFieldValueInput> | null | undefined;
  email: string;
  name?: string | null | undefined;
  notes?: string | null | undefined;
};

export type UpdateTeamMemberInput = {
  /** Null = every brand of the account (owners only). */
  brandIds?: Array<string> | null | undefined;
  /** Omit to keep the name. */
  name?: string | null | undefined;
  scopes: Array<Scope>;
};

export type UpdateTemplateInput = {
  fromEmail?: string | null | undefined;
  fromName?: string | null | undefined;
  name: string;
  replyTo?: string | null | undefined;
};

export type UserKind =
  /** Main account owner: every brand and scope. */
  | 'OWNER'
  /** Team member: the brands and scopes the owner granted. */
  | 'TEAM_MEMBER';

export type ApiKeyFieldsFragment = { id: string, name: string, prefix: string, brandIds: Array<string> | null, scopes: Array<Scope>, createdAt: string, expiresAt: string | null, lastUsedAt: string | null, revokedAt: string | null, active: boolean, brands: Array<{ id: string, name: string }> | null };

export type TeamMemberFieldsFragment = { id: string, name: string | null, email: string, twoFactorEnabled: boolean, brandIds: Array<string> | null, scopes: Array<Scope>, brands: Array<{ id: string, name: string }> | null };

export type AccessApiKeysQueryVariables = Exact<{
  first?: number | null | undefined;
  after?: string | null | undefined;
  last?: number | null | undefined;
  before?: string | null | undefined;
}>;


export type AccessApiKeysQuery = { me: { id: string, apiKeys: { totalCount: number, pageInfo: { hasNextPage: boolean, hasPreviousPage: boolean, startCursor: string | null, endCursor: string | null }, nodes: Array<{ id: string, name: string, prefix: string, brandIds: Array<string> | null, scopes: Array<Scope>, createdAt: string, expiresAt: string | null, lastUsedAt: string | null, revokedAt: string | null, active: boolean, brands: Array<{ id: string, name: string }> | null }> } } | null };

export type AccessCreateApiKeyMutationVariables = Exact<{
  input: ApiKeyInput;
}>;


export type AccessCreateApiKeyMutation = { createApiKey: { key: string, apiKey: { id: string, name: string, prefix: string, brandIds: Array<string> | null, scopes: Array<Scope>, createdAt: string, expiresAt: string | null, lastUsedAt: string | null, revokedAt: string | null, active: boolean, brands: Array<{ id: string, name: string }> | null } } };

export type AccessUpdateApiKeyMutationVariables = Exact<{
  id: string;
  input: ApiKeyInput;
}>;


export type AccessUpdateApiKeyMutation = { updateApiKey: { id: string, name: string, prefix: string, brandIds: Array<string> | null, scopes: Array<Scope>, createdAt: string, expiresAt: string | null, lastUsedAt: string | null, revokedAt: string | null, active: boolean, brands: Array<{ id: string, name: string }> | null } };

export type AccessRevokeApiKeyMutationVariables = Exact<{
  id: string;
}>;


export type AccessRevokeApiKeyMutation = { revokeApiKey: { id: string, name: string, prefix: string, brandIds: Array<string> | null, scopes: Array<Scope>, createdAt: string, expiresAt: string | null, lastUsedAt: string | null, revokedAt: string | null, active: boolean, brands: Array<{ id: string, name: string }> | null } };

export type AccessTeamMembersQueryVariables = Exact<{
  first?: number | null | undefined;
  after?: string | null | undefined;
  last?: number | null | undefined;
  before?: string | null | undefined;
}>;


export type AccessTeamMembersQuery = { me: { id: string, teamMembers: { totalCount: number, pageInfo: { hasNextPage: boolean, hasPreviousPage: boolean, startCursor: string | null, endCursor: string | null }, nodes: Array<{ id: string, name: string | null, email: string, twoFactorEnabled: boolean, brandIds: Array<string> | null, scopes: Array<Scope>, brands: Array<{ id: string, name: string }> | null }> } } | null };

export type AccessCreateTeamMemberMutationVariables = Exact<{
  input: TeamMemberInput;
}>;


export type AccessCreateTeamMemberMutation = { createTeamMember: { id: string, name: string | null, email: string, twoFactorEnabled: boolean, brandIds: Array<string> | null, scopes: Array<Scope>, brands: Array<{ id: string, name: string }> | null } };

export type AccessUpdateTeamMemberMutationVariables = Exact<{
  id: string;
  input: UpdateTeamMemberInput;
}>;


export type AccessUpdateTeamMemberMutation = { updateTeamMember: { id: string, name: string | null, email: string, twoFactorEnabled: boolean, brandIds: Array<string> | null, scopes: Array<Scope>, brands: Array<{ id: string, name: string }> | null } };

export type AccessDeleteTeamMemberMutationVariables = Exact<{
  id: string;
}>;


export type AccessDeleteTeamMemberMutation = { deleteTeamMember: boolean };

export type AccountMeFieldsFragment = { id: string, name: string | null, email: string, company: string | null, timezone: string | null, language: string | null, kind: UserKind, twoFactorEnabled: boolean, sendRate: number | null, strictDelete: boolean, ses: { endpoint: string | null, region: string | null, accessKeyConfigured: boolean, keysStored: boolean, sendQuota: { max24HourSend: number, maxSendRate: number, sentLast24Hours: number } | null } | null };

export type AccountMeQueryVariables = Exact<{ [key: string]: never; }>;


export type AccountMeQuery = { me: { id: string, name: string | null, email: string, company: string | null, timezone: string | null, language: string | null, kind: UserKind, twoFactorEnabled: boolean, sendRate: number | null, strictDelete: boolean, ses: { endpoint: string | null, region: string | null, accessKeyConfigured: boolean, keysStored: boolean, sendQuota: { max24HourSend: number, maxSendRate: number, sentLast24Hours: number } | null } | null } | null };

export type AccountUpdateProfileMutationVariables = Exact<{
  input: UpdateProfileInput;
}>;


export type AccountUpdateProfileMutation = { updateProfile: { id: string, name: string | null, email: string, company: string | null, timezone: string | null, language: string | null, kind: UserKind, twoFactorEnabled: boolean, sendRate: number | null, strictDelete: boolean, ses: { endpoint: string | null, region: string | null, accessKeyConfigured: boolean, keysStored: boolean, sendQuota: { max24HourSend: number, maxSendRate: number, sentLast24Hours: number } | null } | null } };

export type AccountChangePasswordMutationVariables = Exact<{
  input: ChangePasswordInput;
}>;


export type AccountChangePasswordMutation = { changePassword: boolean };

export type AccountBeginTotpEnrollmentMutationVariables = Exact<{ [key: string]: never; }>;


export type AccountBeginTotpEnrollmentMutation = { beginTotpEnrollment: { secret: string, otpauthUrl: string, qrSvg: string } };

export type AccountConfirmTotpMutationVariables = Exact<{
  code: string;
}>;


export type AccountConfirmTotpMutation = { confirmTotp: { id: string, name: string | null, email: string, company: string | null, timezone: string | null, language: string | null, kind: UserKind, twoFactorEnabled: boolean, sendRate: number | null, strictDelete: boolean, ses: { endpoint: string | null, region: string | null, accessKeyConfigured: boolean, keysStored: boolean, sendQuota: { max24HourSend: number, maxSendRate: number, sentLast24Hours: number } | null } | null } };

export type AccountDisableTotpMutationVariables = Exact<{
  code: string;
}>;


export type AccountDisableTotpMutation = { disableTotp: { id: string, name: string | null, email: string, company: string | null, timezone: string | null, language: string | null, kind: UserKind, twoFactorEnabled: boolean, sendRate: number | null, strictDelete: boolean, ses: { endpoint: string | null, region: string | null, accessKeyConfigured: boolean, keysStored: boolean, sendQuota: { max24HourSend: number, maxSendRate: number, sentLast24Hours: number } | null } | null } };

export type AccountSessionsQueryVariables = Exact<{
  first?: number | null | undefined;
  after?: string | null | undefined;
}>;


export type AccountSessionsQuery = { sessions: { totalCount: number, nodes: Array<{ id: string, createdAt: string, lastSeenAt: string, expiresAt: string, ip: string | null, userAgent: string | null, current: boolean }>, pageInfo: { hasNextPage: boolean, endCursor: string | null } } };

export type AccountRevokeSessionMutationVariables = Exact<{
  id: string;
}>;


export type AccountRevokeSessionMutation = { revokeSession: boolean };

export type AccountRevokeOtherSessionsMutationVariables = Exact<{ [key: string]: never; }>;


export type AccountRevokeOtherSessionsMutation = { revokeOtherSessions: number };

export type AccountUpdateSesCredentialsMutationVariables = Exact<{
  input: SesCredentialsInput;
}>;


export type AccountUpdateSesCredentialsMutation = { updateSesCredentials: { id: string, name: string | null, email: string, company: string | null, timezone: string | null, language: string | null, kind: UserKind, twoFactorEnabled: boolean, sendRate: number | null, strictDelete: boolean, ses: { endpoint: string | null, region: string | null, accessKeyConfigured: boolean, keysStored: boolean, sendQuota: { max24HourSend: number, maxSendRate: number, sentLast24Hours: number } | null } | null } };

export type AccountResetSchedulerLockMutationVariables = Exact<{ [key: string]: never; }>;


export type AccountResetSchedulerLockMutation = { resetSchedulerLock: boolean };

export type LoginMutationVariables = Exact<{
  input: LoginInput;
}>;


export type LoginMutation = { login: { status: LoginStatus, me: { id: string, brandScope: Array<string> | null } | null } };

export type VerifyTwoFactorMutationVariables = Exact<{
  code: string;
}>;


export type VerifyTwoFactorMutation = { verifyTwoFactor: { status: LoginStatus, me: { id: string, brandScope: Array<string> | null } | null } };

export type RequestPasswordResetMutationVariables = Exact<{
  email: string;
}>;


export type RequestPasswordResetMutation = { requestPasswordReset: boolean };

export type ResetPasswordMutationVariables = Exact<{
  token: string;
  password: string;
}>;


export type ResetPasswordMutation = { resetPassword: boolean };

export type AutomationRuleFieldsFragment = { id: string, trigger: RuleTrigger, action: RuleAction, notificationEmail: string | null, webhookUrl: string | null, enabled: boolean, list: { id: string, name: string } | null, autoresponder: { id: string, name: string } | null, form: { id: string, name: string } | null };

export type AutomationOverviewQueryVariables = Exact<{
  brandId: string;
}>;


export type AutomationOverviewQuery = { brand: { id: string, rules: { totalCount: number, nodes: Array<{ id: string, trigger: RuleTrigger, action: RuleAction, notificationEmail: string | null, webhookUrl: string | null, enabled: boolean, list: { id: string, name: string } | null, autoresponder: { id: string, name: string } | null, form: { id: string, name: string } | null }> }, autoresponders: { totalCount: number, nodes: Array<{ id: string, name: string, type: AutoresponderType, customField: string | null, list: { id: string, name: string }, emails: { totalCount: number, nodes: Array<{ id: string, enabled: boolean }> } }> }, lists: { nodes: Array<{ id: string, name: string }> } } | null };

export type AutomationCreateRuleMutationVariables = Exact<{
  brandId: string;
  input: RuleInput;
}>;


export type AutomationCreateRuleMutation = { createRule: { id: string, trigger: RuleTrigger, action: RuleAction, notificationEmail: string | null, webhookUrl: string | null, enabled: boolean, list: { id: string, name: string } | null, autoresponder: { id: string, name: string } | null, form: { id: string, name: string } | null } };

export type AutomationUpdateRuleMutationVariables = Exact<{
  id: string;
  input: RuleInput;
}>;


export type AutomationUpdateRuleMutation = { updateRule: { id: string, trigger: RuleTrigger, action: RuleAction, notificationEmail: string | null, webhookUrl: string | null, enabled: boolean, list: { id: string, name: string } | null, autoresponder: { id: string, name: string } | null, form: { id: string, name: string } | null } };

export type AutomationSetRuleEnabledMutationVariables = Exact<{
  id: string;
  enabled: boolean;
}>;


export type AutomationSetRuleEnabledMutation = { setRuleEnabled: { id: string, enabled: boolean } };

export type AutomationDeleteRuleMutationVariables = Exact<{
  id: string;
}>;


export type AutomationDeleteRuleMutation = { deleteRule: boolean };

export type AutoresponderEmailSummaryFieldsFragment = { id: string, subject: string, delayAmount: number, delayUnit: DelayUnit, enabled: boolean, recipients: number, previewUrl: string };

export type AutorespondersForListQueryVariables = Exact<{
  listId: string;
  first?: number | null | undefined;
  after?: string | null | undefined;
}>;


export type AutorespondersForListQuery = { list: { id: string, customFields: Array<{ name: string, type: CustomFieldType }>, autoresponders: { totalCount: number, pageInfo: { hasNextPage: boolean, endCursor: string | null }, nodes: Array<{ id: string, name: string, type: AutoresponderType, customField: string | null, emails: { totalCount: number, nodes: Array<{ id: string, subject: string, delayAmount: number, delayUnit: DelayUnit, enabled: boolean, recipients: number, previewUrl: string }> } }> } } | null };

export type AutorespondersEmailQueryVariables = Exact<{
  id: string;
}>;


export type AutorespondersEmailQuery = { autoresponderEmail: { id: string, subject: string, fromName: string | null, fromEmail: string | null, replyTo: string | null, html: string | null, plainText: string | null, format: EmailFormat, templateJson: unknown, delayAmount: number, delayUnit: DelayUnit, timezone: string | null, enabled: boolean, trackOpens: boolean, trackClicks: boolean, recipients: number, previewUrl: string, segments: { nodes: Array<{ id: string, name: string }> }, excludedSegments: { nodes: Array<{ id: string, name: string }> }, attachments: Array<{ filename: string, size: number, url: string }>, autoresponder: { id: string, name: string, type: AutoresponderType, list: { id: string, name: string, brand: { id: string, fromName: string | null, fromEmail: string | null, replyTo: string | null }, segments: { nodes: Array<{ id: string, name: string }> } } } } | null };

export type AutorespondersCreateMutationVariables = Exact<{
  input: CreateAutoresponderInput;
}>;


export type AutorespondersCreateMutation = { createAutoresponder: { id: string, name: string } };

export type AutorespondersRenameMutationVariables = Exact<{
  id: string;
  name: string;
}>;


export type AutorespondersRenameMutation = { renameAutoresponder: { id: string, name: string } };

export type AutorespondersDeleteMutationVariables = Exact<{
  id: string;
}>;


export type AutorespondersDeleteMutation = { deleteAutoresponder: boolean };

export type AutorespondersCreateEmailMutationVariables = Exact<{
  autoresponderId: string;
  input: AutoresponderEmailInput;
}>;


export type AutorespondersCreateEmailMutation = { createAutoresponderEmail: { id: string } };

export type AutorespondersUpdateEmailMutationVariables = Exact<{
  id: string;
  input: AutoresponderEmailInput;
}>;


export type AutorespondersUpdateEmailMutation = { updateAutoresponderEmail: { id: string, subject: string, fromName: string | null, fromEmail: string | null, replyTo: string | null, delayAmount: number, delayUnit: DelayUnit, timezone: string | null, trackOpens: boolean, trackClicks: boolean } };

export type AutorespondersUpdateEmailContentMutationVariables = Exact<{
  id: string;
  content: EmailContentInput;
}>;


export type AutorespondersUpdateEmailContentMutation = { updateAutoresponderEmailContent: { id: string } };

export type AutorespondersSetEmailEnabledMutationVariables = Exact<{
  id: string;
  enabled: boolean;
}>;


export type AutorespondersSetEmailEnabledMutation = { setAutoresponderEmailEnabled: { id: string, enabled: boolean } };

export type AutorespondersDuplicateEmailMutationVariables = Exact<{
  id: string;
}>;


export type AutorespondersDuplicateEmailMutation = { duplicateAutoresponderEmail: { id: string } };

export type AutorespondersDeleteEmailMutationVariables = Exact<{
  id: string;
}>;


export type AutorespondersDeleteEmailMutation = { deleteAutoresponderEmail: boolean };

export type AutorespondersUploadAttachmentMutationVariables = Exact<{
  id: string;
  file: File;
}>;


export type AutorespondersUploadAttachmentMutation = { uploadAutoresponderAttachment: Array<{ filename: string, size: number, url: string }> };

export type AutorespondersDeleteAttachmentMutationVariables = Exact<{
  id: string;
  filename: string;
}>;


export type AutorespondersDeleteAttachmentMutation = { deleteAutoresponderAttachment: Array<{ filename: string, size: number, url: string }> };

export type BrandsOverviewQueryVariables = Exact<{ [key: string]: never; }>;


export type BrandsOverviewQuery = { brands: { totalCount: number, nodes: Array<{ id: string, name: string, fromName: string | null, fromEmail: string | null, logoUrl: string | null, stats: { listCount: number, subscriberCount: number, campaignCount: number, sentLast30Days: number } }> } };

export type BrandsCreateMutationVariables = Exact<{
  input: BrandInput;
}>;


export type BrandsCreateMutation = { createBrand: { id: string, name: string } };

export type BrandsDuplicateMutationVariables = Exact<{
  id: string;
}>;


export type BrandsDuplicateMutation = { duplicateBrand: { id: string, name: string } };

export type BrandsDeleteMutationVariables = Exact<{
  id: string;
}>;


export type BrandsDeleteMutation = { deleteBrand: boolean };

export type BrandSettingsFieldsFragment = { id: string, name: string, fromName: string | null, fromEmail: string | null, replyTo: string | null, logoUrl: string | null, queryString: string | null, trackOpens: boolean, trackClicks: boolean, defaultDoubleOptIn: boolean, hideListsFromPreferences: boolean, allowedAttachments: string | null, testEmailPrefix: string | null, gdprOnly: boolean, gdprOnlyAutoresponders: boolean, gdprOptions: boolean, captchaProvider: CaptchaProvider, captchaProviderSetting: CaptchaProvider, captchaSiteKey: string | null, captchaSecretSet: boolean, customDomain: string | null, customDomainProtocol: string | null, customDomainEnabled: boolean, sesIdentityStatus: SesIdentityStatus, sendMethod: SendMethod, smtp: { host: string | null, port: number | null, security: SmtpSecurity, username: string | null, passwordSet: boolean }, quota: { allocated: number | null, used: number, resetDay: number | null, nextResetAt: string | null }, sesSetupStatus: { state: SesSetupState, configurationSet: string | null, topicArn: string | null, webhookUrl: string, eventTypes: Array<string>, subscriptionConfirmed: boolean, error: string | null } };

export type BrandSettingsQueryVariables = Exact<{
  id: string;
}>;


export type BrandSettingsQuery = { brand: { id: string, name: string, fromName: string | null, fromEmail: string | null, replyTo: string | null, logoUrl: string | null, queryString: string | null, trackOpens: boolean, trackClicks: boolean, defaultDoubleOptIn: boolean, hideListsFromPreferences: boolean, allowedAttachments: string | null, testEmailPrefix: string | null, gdprOnly: boolean, gdprOnlyAutoresponders: boolean, gdprOptions: boolean, captchaProvider: CaptchaProvider, captchaProviderSetting: CaptchaProvider, captchaSiteKey: string | null, captchaSecretSet: boolean, customDomain: string | null, customDomainProtocol: string | null, customDomainEnabled: boolean, sesIdentityStatus: SesIdentityStatus, sendMethod: SendMethod, smtp: { host: string | null, port: number | null, security: SmtpSecurity, username: string | null, passwordSet: boolean }, quota: { allocated: number | null, used: number, resetDay: number | null, nextResetAt: string | null }, sesSetupStatus: { state: SesSetupState, configurationSet: string | null, topicArn: string | null, webhookUrl: string, eventTypes: Array<string>, subscriptionConfirmed: boolean, error: string | null } } | null };

export type BrandSettingsUpdateMutationVariables = Exact<{
  id: string;
  input: BrandInput;
}>;


export type BrandSettingsUpdateMutation = { updateBrand: { id: string, name: string, fromName: string | null, fromEmail: string | null, replyTo: string | null, logoUrl: string | null, queryString: string | null, trackOpens: boolean, trackClicks: boolean, defaultDoubleOptIn: boolean, hideListsFromPreferences: boolean, allowedAttachments: string | null, testEmailPrefix: string | null, gdprOnly: boolean, gdprOnlyAutoresponders: boolean, gdprOptions: boolean, captchaProvider: CaptchaProvider, captchaProviderSetting: CaptchaProvider, captchaSiteKey: string | null, captchaSecretSet: boolean, customDomain: string | null, customDomainProtocol: string | null, customDomainEnabled: boolean, sesIdentityStatus: SesIdentityStatus, sendMethod: SendMethod, smtp: { host: string | null, port: number | null, security: SmtpSecurity, username: string | null, passwordSet: boolean }, quota: { allocated: number | null, used: number, resetDay: number | null, nextResetAt: string | null }, sesSetupStatus: { state: SesSetupState, configurationSet: string | null, topicArn: string | null, webhookUrl: string, eventTypes: Array<string>, subscriptionConfirmed: boolean, error: string | null } } };

export type BrandSettingsUploadLogoMutationVariables = Exact<{
  id: string;
  file: File;
}>;


export type BrandSettingsUploadLogoMutation = { uploadBrandLogo: { id: string, logoUrl: string | null } };

export type BrandSettingsDeleteLogoMutationVariables = Exact<{
  id: string;
}>;


export type BrandSettingsDeleteLogoMutation = { deleteBrandLogo: { id: string, logoUrl: string | null } };

export type BrandSettingsVerifySesMutationVariables = Exact<{
  brandId: string;
}>;


export type BrandSettingsVerifySesMutation = { verifySesIdentity: SesIdentityStatus };

export type BrandTeamQueryVariables = Exact<{
  id: string;
  first?: number | null | undefined;
  after?: string | null | undefined;
  last?: number | null | undefined;
  before?: string | null | undefined;
}>;


export type BrandTeamQuery = { brand: { id: string, team: { totalCount: number, pageInfo: { hasNextPage: boolean, hasPreviousPage: boolean, startCursor: string | null, endCursor: string | null }, nodes: Array<{ id: string, name: string | null, email: string, twoFactorEnabled: boolean, scopes: Array<Scope> }> } } | null };

export type BrandSetupSesEventsMutationVariables = Exact<{
  brandId: string;
}>;


export type BrandSetupSesEventsMutation = { setupSesEvents: { state: SesSetupState, configurationSet: string | null, topicArn: string | null, webhookUrl: string, eventTypes: Array<string>, subscriptionConfirmed: boolean, error: string | null } };

export type CampaignRowFieldsFragment = { id: string, title: string, subject: string, label: string | null, status: CampaignStatus, recipients: number, toSend: number, scheduledAt: string | null, sentAt: string | null, createdAt: string | null, timezone: string | null, stats: { recipients: number, opensTracked: boolean, openRate: number, clickRate: number, uniqueOpens: number, uniqueClicks: number } };

export type CampaignListQueryVariables = Exact<{
  brandId: string;
  first?: number | null | undefined;
  after?: string | null | undefined;
  last?: number | null | undefined;
  before?: string | null | undefined;
  status?: CampaignStatus | null | undefined;
  search?: string | null | undefined;
}>;


export type CampaignListQuery = { brand: { id: string, name: string, campaigns: { totalCount: number, pageInfo: { hasNextPage: boolean, hasPreviousPage: boolean, startCursor: string | null, endCursor: string | null }, edges: Array<{ cursor: string, node: { id: string, title: string, subject: string, label: string | null, status: CampaignStatus, recipients: number, toSend: number, scheduledAt: string | null, sentAt: string | null, createdAt: string | null, timezone: string | null, stats: { recipients: number, opensTracked: boolean, openRate: number, clickRate: number, uniqueOpens: number, uniqueClicks: number } } }> } } | null };

export type CampaignNewDefaultsQueryVariables = Exact<{
  brandId: string;
}>;


export type CampaignNewDefaultsQuery = { brand: { id: string, name: string, fromName: string | null, fromEmail: string | null, replyTo: string | null, templates: { nodes: Array<{ id: string, name: string }> } } | null };

export type CampaignCreateMutationVariables = Exact<{
  brandId: string;
  input: CreateCampaignInput;
}>;


export type CampaignCreateMutation = { createCampaign: { id: string } };

export type CampaignDuplicateMutationVariables = Exact<{
  id: string;
}>;


export type CampaignDuplicateMutation = { duplicateCampaign: { id: string, title: string } };

export type CampaignDeleteMutationVariables = Exact<{
  id: string;
}>;


export type CampaignDeleteMutation = { deleteCampaign: boolean };

export type CampaignAttachmentFieldsFragment = { filename: string, size: number, url: string };

export type CampaignEditFieldsFragment = { id: string, title: string, label: string | null, subject: string, fromName: string, fromEmail: string, replyTo: string, status: CampaignStatus, html: string | null, plainText: string | null, format: EmailFormat, templateJson: unknown, queryString: string | null, trackOpens: boolean, trackClicks: boolean, scheduledAt: string | null, timezone: string | null, ignoreLinkChecks: boolean, previewUrl: string, attachments: Array<{ filename: string, size: number, url: string }>, audience: { lists: { nodes: Array<{ id: string }> }, excludedLists: { nodes: Array<{ id: string }> }, segments: { nodes: Array<{ id: string }> }, excludedSegments: { nodes: Array<{ id: string }> } } };

export type CampaignEditQueryVariables = Exact<{
  id: string;
}>;


export type CampaignEditQuery = { campaign: { id: string, title: string, label: string | null, subject: string, fromName: string, fromEmail: string, replyTo: string, status: CampaignStatus, html: string | null, plainText: string | null, format: EmailFormat, templateJson: unknown, queryString: string | null, trackOpens: boolean, trackClicks: boolean, scheduledAt: string | null, timezone: string | null, ignoreLinkChecks: boolean, previewUrl: string, brand: { id: string, name: string }, attachments: Array<{ filename: string, size: number, url: string }>, audience: { lists: { nodes: Array<{ id: string }> }, excludedLists: { nodes: Array<{ id: string }> }, segments: { nodes: Array<{ id: string }> }, excludedSegments: { nodes: Array<{ id: string }> } } } | null };

export type CampaignAudienceOptionsQueryVariables = Exact<{
  brandId: string;
}>;


export type CampaignAudienceOptionsQuery = { brand: { id: string, lists: { nodes: Array<{ id: string, name: string, counts: { active: number } }> }, segments: { nodes: Array<{ id: string, name: string, subscriberCount: number, list: { id: string, name: string } }> } } | null };

export type CampaignAudienceSizeQueryVariables = Exact<{
  brandId: string;
  audience: AudienceInput;
}>;


export type CampaignAudienceSizeQuery = { audienceSize: number };

export type CampaignLinkCheckQueryVariables = Exact<{
  id: string;
}>;


export type CampaignLinkCheckQuery = { checkCampaignLinks: Array<{ url: string, state: LinkCheckState, httpStatus: number | null }> };

export type CampaignUpdateMutationVariables = Exact<{
  id: string;
  input: UpdateCampaignInput;
}>;


export type CampaignUpdateMutation = { updateCampaign: { id: string, title: string, label: string | null, subject: string, fromName: string, fromEmail: string, replyTo: string, status: CampaignStatus, html: string | null, plainText: string | null, format: EmailFormat, templateJson: unknown, queryString: string | null, trackOpens: boolean, trackClicks: boolean, scheduledAt: string | null, timezone: string | null, ignoreLinkChecks: boolean, previewUrl: string, attachments: Array<{ filename: string, size: number, url: string }>, audience: { lists: { nodes: Array<{ id: string }> }, excludedLists: { nodes: Array<{ id: string }> }, segments: { nodes: Array<{ id: string }> }, excludedSegments: { nodes: Array<{ id: string }> } } } };

export type CampaignUpdateContentMutationVariables = Exact<{
  id: string;
  content: EmailContentInput;
}>;


export type CampaignUpdateContentMutation = { updateCampaignContent: { id: string } };

export type CampaignUpdateAudienceMutationVariables = Exact<{
  id: string;
  audience: AudienceInput;
}>;


export type CampaignUpdateAudienceMutation = { updateCampaignAudience: { id: string, title: string, label: string | null, subject: string, fromName: string, fromEmail: string, replyTo: string, status: CampaignStatus, html: string | null, plainText: string | null, format: EmailFormat, templateJson: unknown, queryString: string | null, trackOpens: boolean, trackClicks: boolean, scheduledAt: string | null, timezone: string | null, ignoreLinkChecks: boolean, previewUrl: string, attachments: Array<{ filename: string, size: number, url: string }>, audience: { lists: { nodes: Array<{ id: string }> }, excludedLists: { nodes: Array<{ id: string }> }, segments: { nodes: Array<{ id: string }> }, excludedSegments: { nodes: Array<{ id: string }> } } } };

export type CampaignScheduleMutationVariables = Exact<{
  id: string;
  input: ScheduleCampaignInput;
}>;


export type CampaignScheduleMutation = { scheduleCampaign: { id: string, status: CampaignStatus, scheduledAt: string | null, timezone: string | null } };

export type CampaignUnscheduleMutationVariables = Exact<{
  id: string;
}>;


export type CampaignUnscheduleMutation = { unscheduleCampaign: { id: string, status: CampaignStatus, scheduledAt: string | null } };

export type CampaignSendNowMutationVariables = Exact<{
  id: string;
  audience: AudienceInput;
}>;


export type CampaignSendNowMutation = { sendCampaignNow: { id: string, status: CampaignStatus } };

export type CampaignDismissLinkChecksMutationVariables = Exact<{
  id: string;
}>;


export type CampaignDismissLinkChecksMutation = { dismissLinkChecks: { id: string, ignoreLinkChecks: boolean } };

export type CampaignUploadAttachmentMutationVariables = Exact<{
  id: string;
  file: File;
}>;


export type CampaignUploadAttachmentMutation = { uploadCampaignAttachment: Array<{ filename: string, size: number, url: string }> };

export type CampaignDeleteAttachmentMutationVariables = Exact<{
  id: string;
  filename: string;
}>;


export type CampaignDeleteAttachmentMutation = { deleteCampaignAttachment: Array<{ filename: string, size: number, url: string }> };

export type CampaignFetchHtmlMutationVariables = Exact<{
  brandId: string;
  url: string;
}>;


export type CampaignFetchHtmlMutation = { fetchHtmlFromUrl: string };

export type CampaignReadHtmlUploadMutationVariables = Exact<{
  file: File;
}>;


export type CampaignReadHtmlUploadMutation = { readHtmlUpload: string };

export type CampaignProgressSubscriptionVariables = Exact<{
  id: string;
}>;


export type CampaignProgressSubscription = { campaignProgress: { campaignId: string, status: CampaignStatus, recipients: number, toSend: number, errors: number, progress: number } };

export type ReportPageInfoFragment = { hasNextPage: boolean, hasPreviousPage: boolean, startCursor: string | null, endCursor: string | null };

export type CampaignReportQueryVariables = Exact<{
  id: string;
  bucket?: TimelineBucket | null | undefined;
}>;


export type CampaignReportQuery = { campaign: { id: string, title: string, subject: string, label: string | null, status: CampaignStatus, fromName: string, fromEmail: string, recipients: number, toSend: number, sentAt: string | null, scheduledAt: string | null, timezone: string | null, previewUrl: string, webVersionUrl: string | null, brand: { id: string, name: string }, report: { title: string, subject: string, sentAt: string | null, fromName: string | null, fromEmail: string | null, recipients: number, toSend: number, sent: number, delivered: number, deliveryTracked: boolean, opensTracked: boolean, unopened: number, uniqueOpens: number, totalOpens: number, uniqueClicks: number, totalClicks: number, machineOpens: number, machineClicks: number, unsubscribed: number, bounced: number, bouncedHard: number, bouncedSoft: number, complained: number, rejected: number, deliveryRate: number, bounceRate: number, complaintRate: number, unsubscribeRate: number, openRate: number, clickRate: number, clickToOpenRate: number, score: number, geoAttribution: string | null, lists: Array<{ id: string, name: string }>, segments: Array<{ id: string, name: string }>, scoreBreakdown: Array<{ label: string, impact: number, value: number }>, devices: Array<{ kind: DeviceKind, count: number }>, clients: Array<{ name: string, count: number }>, topCountries: Array<{ country: string, count: number }>, topRegions: Array<{ name: string, count: number }>, topCities: Array<{ name: string, count: number }>, timeline: Array<{ at: string, opens: number, clicks: number }> } } | null };

export type ReportEngagementPageFragment = { totalCount: number, pageInfo: { hasNextPage: boolean, hasPreviousPage: boolean, startCursor: string | null, endCursor: string | null }, nodes: Array<{ subscriberId: string, email: string, name: string | null, firstAt: string | null, lastAt: string | null, count: number }> };

export type ReportDeliveryPageFragment = { totalCount: number, pageInfo: { hasNextPage: boolean, hasPreviousPage: boolean, startCursor: string | null, endCursor: string | null }, nodes: Array<{ subscriberId: string, email: string, name: string | null, at: string | null, detail: string | null, bounceType: BounceKind | null }> };

export type ReportOpenedQueryVariables = Exact<{
  id: string;
  first?: number | null | undefined;
  after?: string | null | undefined;
  last?: number | null | undefined;
  before?: string | null | undefined;
  includeMachine: boolean;
}>;


export type ReportOpenedQuery = { campaign: { id: string, report: { opened: { totalCount: number, pageInfo: { hasNextPage: boolean, hasPreviousPage: boolean, startCursor: string | null, endCursor: string | null }, nodes: Array<{ subscriberId: string, email: string, name: string | null, firstAt: string | null, lastAt: string | null, count: number }> } } } | null };

export type ReportClickedQueryVariables = Exact<{
  id: string;
  first?: number | null | undefined;
  after?: string | null | undefined;
  last?: number | null | undefined;
  before?: string | null | undefined;
  linkId?: string | null | undefined;
  includeMachine: boolean;
}>;


export type ReportClickedQuery = { campaign: { id: string, report: { clicked: { totalCount: number, pageInfo: { hasNextPage: boolean, hasPreviousPage: boolean, startCursor: string | null, endCursor: string | null }, nodes: Array<{ subscriberId: string, email: string, name: string | null, firstAt: string | null, lastAt: string | null, count: number }> } } } | null };

export type ReportDeliveryQueryVariables = Exact<{
  id: string;
  first?: number | null | undefined;
  after?: string | null | undefined;
  last?: number | null | undefined;
  before?: string | null | undefined;
  delivered: boolean;
  bounced: boolean;
  complained: boolean;
}>;


export type ReportDeliveryQuery = { campaign: { id: string, report: { deliveredRecipients?: { totalCount: number, pageInfo: { hasNextPage: boolean, hasPreviousPage: boolean, startCursor: string | null, endCursor: string | null }, nodes: Array<{ subscriberId: string, email: string, name: string | null, at: string | null, detail: string | null, bounceType: BounceKind | null }> }, bouncedRecipients?: { totalCount: number, pageInfo: { hasNextPage: boolean, hasPreviousPage: boolean, startCursor: string | null, endCursor: string | null }, nodes: Array<{ subscriberId: string, email: string, name: string | null, at: string | null, detail: string | null, bounceType: BounceKind | null }> }, complainedRecipients?: { totalCount: number, pageInfo: { hasNextPage: boolean, hasPreviousPage: boolean, startCursor: string | null, endCursor: string | null }, nodes: Array<{ subscriberId: string, email: string, name: string | null, at: string | null, detail: string | null, bounceType: BounceKind | null }> } } } | null };

export type ReportUnsubscribedQueryVariables = Exact<{
  id: string;
  first?: number | null | undefined;
  after?: string | null | undefined;
  last?: number | null | undefined;
  before?: string | null | undefined;
}>;


export type ReportUnsubscribedQuery = { campaign: { id: string, report: { unsubscribedSubscribers: { totalCount: number, pageInfo: { hasNextPage: boolean, hasPreviousPage: boolean, startCursor: string | null, endCursor: string | null }, nodes: Array<{ subscriberId: string | null, email: string, name: string | null, at: string | null }> } } } | null };

export type ReportLinksQueryVariables = Exact<{
  id: string;
  first?: number | null | undefined;
  after?: string | null | undefined;
  last?: number | null | undefined;
  before?: string | null | undefined;
}>;


export type ReportLinksQuery = { campaign: { id: string, report: { links: { totalCount: number, pageInfo: { hasNextPage: boolean, hasPreviousPage: boolean, startCursor: string | null, endCursor: string | null }, nodes: Array<{ id: string, url: string, uniqueClicks: number, totalClicks: number }> } } } | null };

export type CampaignStatusPollQueryVariables = Exact<{
  id: string;
}>;


export type CampaignStatusPollQuery = { campaign: { id: string, status: CampaignStatus, recipients: number, toSend: number } | null };

export type CampaignStopMutationVariables = Exact<{
  id: string;
}>;


export type CampaignStopMutation = { stopCampaign: { id: string, status: CampaignStatus } };

export type CampaignSaveAsTemplateMutationVariables = Exact<{
  id: string;
  name: string;
}>;


export type CampaignSaveAsTemplateMutation = { saveCampaignAsTemplate: { id: string, name: string } };

export type MeQueryVariables = Exact<{ [key: string]: never; }>;


export type MeQuery = { me: { id: string, name: string | null, email: string, company: string | null, timezone: string | null, kind: UserKind, brandScope: Array<string> | null, twoFactorEnabled: boolean, scopes: Array<Scope> } | null };

export type ShellBrandsQueryVariables = Exact<{ [key: string]: never; }>;


export type ShellBrandsQuery = { brands: { nodes: Array<{ id: string, name: string, fromEmail: string | null, logoUrl: string | null }> } };

export type SearchQueryVariables = Exact<{
  query: string;
  first?: number | null | undefined;
}>;


export type SearchQuery = { search: Array<{ kind: SearchHitKind, id: string, title: string, subtitle: string | null, brandId: string, listId: string | null }> };

export type LogoutMutationVariables = Exact<{ [key: string]: never; }>;


export type LogoutMutation = { logout: boolean };

export type DashboardOverviewQueryVariables = Exact<{
  id: string;
  days?: number | null | undefined;
}>;


export type DashboardOverviewQuery = { brand: { id: string, name: string, stats: { listCount: number, subscriberCount: number, campaignCount: number, sentLast30Days: number }, dashboard: { totalSubscribers: number, subscriberDelta: number, campaignsSent: number, recipients: number, avgOpenRate: number, avgClickRate: number, series: Array<{ date: string, sent: number, opens: number, clicks: number, subscribed: number, unsubscribed: number }> }, campaigns: { nodes: Array<{ id: string, title: string, subject: string, status: CampaignStatus, sentAt: string | null, scheduledAt: string | null, createdAt: string | null, stats: { recipients: number, opensTracked: boolean, openRate: number, clickRate: number } }> }, lists: { totalCount: number, nodes: Array<{ id: string, name: string, counts: { active: number, total: number } }> } } | null };

export type DeliverabilitySuppressionsQueryVariables = Exact<{
  brandId: string;
  first?: number | null | undefined;
  after?: string | null | undefined;
  last?: number | null | undefined;
  before?: string | null | undefined;
  search?: string | null | undefined;
}>;


export type DeliverabilitySuppressionsQuery = { brand: { id: string, suppressions: { totalCount: number, pageInfo: { hasNextPage: boolean, hasPreviousPage: boolean, startCursor: string | null, endCursor: string | null }, nodes: Array<{ id: string, email: string, createdAt: string | null, blockAttempts: number }> } } | null };

export type DeliverabilityBlockedDomainsQueryVariables = Exact<{
  brandId: string;
  first?: number | null | undefined;
  after?: string | null | undefined;
  last?: number | null | undefined;
  before?: string | null | undefined;
  search?: string | null | undefined;
}>;


export type DeliverabilityBlockedDomainsQuery = { brand: { id: string, blockedDomains: { totalCount: number, pageInfo: { hasNextPage: boolean, hasPreviousPage: boolean, startCursor: string | null, endCursor: string | null }, nodes: Array<{ id: string, domain: string, createdAt: string | null, blockAttempts: number }> } } | null };

export type DeliverabilityAddSuppressionsMutationVariables = Exact<{
  brandId: string;
  emails: Array<string> | string;
}>;


export type DeliverabilityAddSuppressionsMutation = { addSuppressions: { affected: number } };

export type DeliverabilityImportSuppressionsMutationVariables = Exact<{
  brandId: string;
  file: File;
}>;


export type DeliverabilityImportSuppressionsMutation = { importSuppressions: { affected: number } };

export type DeliverabilityDeleteSuppressionMutationVariables = Exact<{
  id: string;
}>;


export type DeliverabilityDeleteSuppressionMutation = { deleteSuppression: boolean };

export type DeliverabilityClearSuppressionsMutationVariables = Exact<{
  brandId: string;
}>;


export type DeliverabilityClearSuppressionsMutation = { clearSuppressions: { affected: number } };

export type DeliverabilityAddBlockedDomainsMutationVariables = Exact<{
  brandId: string;
  domains: Array<string> | string;
}>;


export type DeliverabilityAddBlockedDomainsMutation = { addBlockedDomains: { affected: number } };

export type DeliverabilityImportBlockedDomainsMutationVariables = Exact<{
  brandId: string;
  file: File;
}>;


export type DeliverabilityImportBlockedDomainsMutation = { importBlockedDomains: { affected: number } };

export type DeliverabilityDeleteBlockedDomainMutationVariables = Exact<{
  id: string;
}>;


export type DeliverabilityDeleteBlockedDomainMutation = { deleteBlockedDomain: boolean };

export type DeliverabilityClearBlockedDomainsMutationVariables = Exact<{
  brandId: string;
}>;


export type DeliverabilityClearBlockedDomainsMutation = { clearBlockedDomains: { affected: number } };

export type CompileMjmlQueryVariables = Exact<{
  mjml: string;
}>;


export type CompileMjmlQuery = { compileMjml: string };

export type SendTestEmailMutationVariables = Exact<{
  input: SendTestEmailInput;
}>;


export type SendTestEmailMutation = { sendTestEmail: boolean };

export type BrandMediaQueryVariables = Exact<{
  brandId: string;
  first?: number | null | undefined;
  after?: string | null | undefined;
  search?: string | null | undefined;
}>;


export type BrandMediaQuery = { brand: { id: string, media: { nodes: Array<{ id: string, url: string, thumbnailUrl: string | null, filename: string, mimeType: string | null, size: number | null, width: number | null, height: number | null, alt: string | null }>, pageInfo: { hasNextPage: boolean, endCursor: string | null } } } | null };

export type UploadMediaAssetMutationVariables = Exact<{
  brandId: string;
  file: File;
  alt?: string | null | undefined;
}>;


export type UploadMediaAssetMutation = { uploadMediaAsset: { id: string, url: string, thumbnailUrl: string | null, filename: string, mimeType: string | null, size: number | null, width: number | null, height: number | null, alt: string | null } };

export type DeleteMediaAssetsMutationVariables = Exact<{
  ids: Array<string> | string;
}>;


export type DeleteMediaAssetsMutation = { deleteMediaAssets: number };

export type MediaAssetFieldsFragment = { id: string, url: string, thumbnailUrl: string | null, filename: string, mimeType: string | null, size: number | null, width: number | null, height: number | null, alt: string | null };

export type PlainTextFromHtmlQueryVariables = Exact<{
  html: string;
}>;


export type PlainTextFromHtmlQuery = { plainTextFromHtml: string };

export type PersonalizationFieldsFragment = { syntax: string, mergeTags: Array<{ label: string, value: string, group: string | null, sample: string | null, description: string | null }>, logicTags: Array<{ label: string, open: string, close: string, group: string | null, description: string | null }>, displayConditions: Array<{ label: string, before: string, after: string, group: string | null, description: string | null }> };

export type BrandPersonalizationQueryVariables = Exact<{
  brandId: string;
}>;


export type BrandPersonalizationQuery = { brand: { id: string, personalization: { syntax: string, mergeTags: Array<{ label: string, value: string, group: string | null, sample: string | null, description: string | null }>, logicTags: Array<{ label: string, open: string, close: string, group: string | null, description: string | null }>, displayConditions: Array<{ label: string, before: string, after: string, group: string | null, description: string | null }> } } | null };

export type ListPersonalizationQueryVariables = Exact<{
  listId: string;
}>;


export type ListPersonalizationQuery = { list: { id: string, personalization: { syntax: string, mergeTags: Array<{ label: string, value: string, group: string | null, sample: string | null, description: string | null }>, logicTags: Array<{ label: string, open: string, close: string, group: string | null, description: string | null }>, displayConditions: Array<{ label: string, before: string, after: string, group: string | null, description: string | null }> } } | null };

export type RenderPreviewQueryVariables = Exact<{
  input: RenderPreviewInput;
}>;


export type RenderPreviewQuery = { renderPreview: { content: unknown, subject: string | null, subscriberFound: boolean } };

export type PreviewSubscriberSearchQueryVariables = Exact<{
  listId: string;
  search?: string | null | undefined;
  first?: number | null | undefined;
}>;


export type PreviewSubscriberSearchQuery = { list: { id: string, subscribers: { nodes: Array<{ id: string, email: string, name: string | null }> } } | null };

export type ContentVersionSummaryFragment = { id: string, createdAt: string, isAutomatic: boolean, label: string | null, author: { id: string, name: string | null } | null };

export type CampaignVersionsQueryVariables = Exact<{
  id: string;
  first?: number | null | undefined;
}>;


export type CampaignVersionsQuery = { campaign: { id: string, versions: { nodes: Array<{ id: string, createdAt: string, isAutomatic: boolean, label: string | null, author: { id: string, name: string | null } | null }> } } | null };

export type TemplateVersionsQueryVariables = Exact<{
  id: string;
  first?: number | null | undefined;
}>;


export type TemplateVersionsQuery = { template: { id: string, versions: { nodes: Array<{ id: string, createdAt: string, isAutomatic: boolean, label: string | null, author: { id: string, name: string | null } | null }> } } | null };

export type AresEmailVersionsQueryVariables = Exact<{
  id: string;
  first?: number | null | undefined;
}>;


export type AresEmailVersionsQuery = { autoresponderEmail: { id: string, versions: { nodes: Array<{ id: string, createdAt: string, isAutomatic: boolean, label: string | null, author: { id: string, name: string | null } | null }> } } | null };

export type ContentVersionQueryVariables = Exact<{
  id: string;
}>;


export type ContentVersionQuery = { contentVersion: { id: string, content: unknown, html: string | null } | null };

export type CreateContentVersionMutationVariables = Exact<{
  input: CreateContentVersionInput;
}>;


export type CreateContentVersionMutation = { createContentVersion: { id: string, createdAt: string, isAutomatic: boolean, label: string | null, author: { id: string, name: string | null } | null } };

export type RestoreContentVersionMutationVariables = Exact<{
  id: string;
}>;


export type RestoreContentVersionMutation = { restoreContentVersion: { id: string, createdAt: string, content: unknown, html: string | null, plainText: string | null, format: EmailFormat } };

export type FormFieldDefFieldsFragment = { name: string, label: string | null, kind: FormFieldKind, required: boolean, hint: string | null, placeholder: string | null, syncToList: boolean, options: Array<{ value: string, label: string | null }> };

export type FormSummaryFieldsFragment = { id: string, name: string, subscribeMode: FormSubscribeMode, submissionCount: number, createdAt: string, updatedAt: string, list: { id: string, name: string } | null };

export type FormDetailFieldsFragment = { id: string, name: string, subscribeMode: FormSubscribeMode, submissionCount: number, createdAt: string, updatedAt: string, fields: Array<{ name: string, label: string | null, kind: FormFieldKind, required: boolean, hint: string | null, placeholder: string | null, syncToList: boolean, options: Array<{ value: string, label: string | null }> }>, list: { id: string, name: string } | null };

export type FormSubmissionFieldsFragment = { id: string, email: string, name: string | null, locale: string | null, fields: unknown, message: string | null, pageUrl: string | null, referrer: string | null, utm: unknown, country: string | null, outcome: SubscribeOutcome | null, createdAt: string, consent: { processing: boolean, marketing: boolean, givenAt: string, text: string | null }, subscriber: { id: string, list: { id: string } } | null };

export type FormsIndexQueryVariables = Exact<{
  brandId: string;
  first?: number | null | undefined;
  after?: string | null | undefined;
  last?: number | null | undefined;
  before?: string | null | undefined;
}>;


export type FormsIndexQuery = { brand: { id: string, forms: { totalCount: number, pageInfo: { hasNextPage: boolean, hasPreviousPage: boolean, startCursor: string | null, endCursor: string | null }, nodes: Array<{ id: string, name: string, subscribeMode: FormSubscribeMode, submissionCount: number, createdAt: string, updatedAt: string, fields: Array<{ name: string, label: string | null, kind: FormFieldKind, required: boolean, hint: string | null, placeholder: string | null, syncToList: boolean, options: Array<{ value: string, label: string | null }> }>, list: { id: string, name: string } | null }> } } | null };

export type FormDetailQueryVariables = Exact<{
  id: string;
}>;


export type FormDetailQuery = { form: { id: string, name: string, subscribeMode: FormSubscribeMode, submissionCount: number, createdAt: string, updatedAt: string, fields: Array<{ name: string, label: string | null, kind: FormFieldKind, required: boolean, hint: string | null, placeholder: string | null, syncToList: boolean, options: Array<{ value: string, label: string | null }> }>, list: { id: string, name: string } | null } | null };

export type FormSubmissionsQueryVariables = Exact<{
  id: string;
  first?: number | null | undefined;
  after?: string | null | undefined;
  last?: number | null | undefined;
  before?: string | null | undefined;
  search?: string | null | undefined;
}>;


export type FormSubmissionsQuery = { form: { id: string, submissions: { totalCount: number, pageInfo: { hasNextPage: boolean, hasPreviousPage: boolean, startCursor: string | null, endCursor: string | null }, nodes: Array<{ id: string, email: string, name: string | null, locale: string | null, fields: unknown, message: string | null, pageUrl: string | null, referrer: string | null, utm: unknown, country: string | null, outcome: SubscribeOutcome | null, createdAt: string, consent: { processing: boolean, marketing: boolean, givenAt: string, text: string | null }, subscriber: { id: string, list: { id: string } } | null }> } } | null };

export type FormListOptionsQueryVariables = Exact<{
  brandId: string;
}>;


export type FormListOptionsQuery = { brand: { id: string, lists: { nodes: Array<{ id: string, name: string }> } } | null };

export type FormOptionsQueryVariables = Exact<{
  brandId: string;
}>;


export type FormOptionsQuery = { brand: { id: string, forms: { nodes: Array<{ id: string, name: string }> } } | null };

export type FormsCreateMutationVariables = Exact<{
  brandId: string;
  input: FormInput;
}>;


export type FormsCreateMutation = { createForm: { id: string, name: string, subscribeMode: FormSubscribeMode, submissionCount: number, createdAt: string, updatedAt: string, fields: Array<{ name: string, label: string | null, kind: FormFieldKind, required: boolean, hint: string | null, placeholder: string | null, syncToList: boolean, options: Array<{ value: string, label: string | null }> }>, list: { id: string, name: string } | null } };

export type FormsUpdateMutationVariables = Exact<{
  id: string;
  input: FormInput;
}>;


export type FormsUpdateMutation = { updateForm: { id: string, name: string, subscribeMode: FormSubscribeMode, submissionCount: number, createdAt: string, updatedAt: string, fields: Array<{ name: string, label: string | null, kind: FormFieldKind, required: boolean, hint: string | null, placeholder: string | null, syncToList: boolean, options: Array<{ value: string, label: string | null }> }>, list: { id: string, name: string } | null } };

export type FormsDeleteMutationVariables = Exact<{
  id: string;
}>;


export type FormsDeleteMutation = { deleteForm: boolean };

export type ImportJobFieldsFragment = { id: string, mode: ImportMode, status: ImportStatus, filename: string | null, totalRows: number | null, processedRows: number, affected: number, skipped: number, error: string | null, skippedRowsUrl: string | null, startedAt: string, finishedAt: string | null };

export type ImportsLatestQueryVariables = Exact<{
  listId: string;
}>;


export type ImportsLatestQuery = { list: { id: string, latestImport: { id: string, mode: ImportMode, status: ImportStatus, filename: string | null, totalRows: number | null, processedRows: number, affected: number, skipped: number, error: string | null, skippedRowsUrl: string | null, startedAt: string, finishedAt: string | null } | null } | null };

export type ImportsJobQueryVariables = Exact<{
  id: string;
}>;


export type ImportsJobQuery = { importJob: { id: string, mode: ImportMode, status: ImportStatus, filename: string | null, totalRows: number | null, processedRows: number, affected: number, skipped: number, error: string | null, skippedRowsUrl: string | null, startedAt: string, finishedAt: string | null } | null };

export type ImportsStartMutationVariables = Exact<{
  input: StartImportInput;
}>;


export type ImportsStartMutation = { startSubscriberImport: { id: string, mode: ImportMode, status: ImportStatus, filename: string | null, totalRows: number | null, processedRows: number, affected: number, skipped: number, error: string | null, skippedRowsUrl: string | null, startedAt: string, finishedAt: string | null } };

export type ImportsCancelMutationVariables = Exact<{
  id: string;
}>;


export type ImportsCancelMutation = { cancelImport: { id: string, mode: ImportMode, status: ImportStatus, filename: string | null, totalRows: number | null, processedRows: number, affected: number, skipped: number, error: string | null, skippedRowsUrl: string | null, startedAt: string, finishedAt: string | null } };

export type ListCountsFieldsFragment = { active: number, unconfirmed: number, unsubscribed: number, bounced: number, softBounced: number, complained: number, total: number };

export type ListsIndexQueryVariables = Exact<{
  brandId: string;
  first?: number | null | undefined;
  after?: string | null | undefined;
  last?: number | null | undefined;
  before?: string | null | undefined;
  search?: string | null | undefined;
}>;


export type ListsIndexQuery = { brand: { id: string, name: string, lists: { totalCount: number, pageInfo: { hasNextPage: boolean, hasPreviousPage: boolean, startCursor: string | null, endCursor: string | null }, nodes: Array<{ id: string, name: string, hidden: boolean, doubleOptIn: boolean, counts: { active: number, unconfirmed: number, unsubscribed: number, bounced: number, softBounced: number, complained: number, total: number } }> } } | null };

export type ListDetailQueryVariables = Exact<{
  id: string;
}>;


export type ListDetailQuery = { list: { id: string, name: string, hidden: boolean, doubleOptIn: boolean, brand: { id: string, name: string }, counts: { active: number, unconfirmed: number, unsubscribed: number, bounced: number, softBounced: number, complained: number, total: number }, customFields: Array<{ name: string, type: CustomFieldType }> } | null };

export type ListSettingsQueryVariables = Exact<{
  id: string;
}>;


export type ListSettingsQuery = { list: { id: string, name: string, doubleOptIn: boolean, subscribedUrl: string | null, confirmUrl: string | null, alreadySubscribedUrl: string | null, unsubscribedUrl: string | null, noConsentUrl: string | null, reconsentSuccessUrl: string | null, unsubscribeFromAllLists: boolean, unsubscribeConfirm: boolean, gdprEnabled: boolean, marketingPermission: string | null, whatToExpect: string | null, confirmationEmail: { enabled: boolean, subject: string | null, body: string | null, missingConfirmationLink: boolean }, thankYouEmail: { enabled: boolean, subject: string | null, body: string | null }, goodbyeEmail: { enabled: boolean, subject: string | null, body: string | null } } | null };

export type ListEmbedQueryVariables = Exact<{
  id: string;
}>;


export type ListEmbedQuery = { list: { id: string, embed: { subscribeUrl: string, htmlForm: string, iframe: string } } | null };

export type ListsCreateMutationVariables = Exact<{
  brandId: string;
  input: CreateListInput;
}>;


export type ListsCreateMutation = { createList: { id: string, name: string } };

export type ListsUpdateMutationVariables = Exact<{
  id: string;
  input: UpdateListInput;
}>;


export type ListsUpdateMutation = { updateList: { id: string, name: string } };

export type ListsDeleteMutationVariables = Exact<{
  id: string;
}>;


export type ListsDeleteMutation = { deleteList: boolean };

export type ListsSetHiddenMutationVariables = Exact<{
  id: string;
  hidden: boolean;
}>;


export type ListsSetHiddenMutation = { setListHidden: { id: string, hidden: boolean } };

export type ListsAddCustomFieldMutationVariables = Exact<{
  listId: string;
  name: string;
  type: CustomFieldType;
}>;


export type ListsAddCustomFieldMutation = { addCustomField: { id: string, customFields: Array<{ name: string, type: CustomFieldType }> } };

export type ListsDeleteCustomFieldMutationVariables = Exact<{
  listId: string;
  name: string;
}>;


export type ListsDeleteCustomFieldMutation = { deleteCustomField: { id: string, customFields: Array<{ name: string, type: CustomFieldType }> } };

export type ListsRunHousekeepingMutationVariables = Exact<{
  listId: string;
  action: HousekeepingAction;
  days?: number | null | undefined;
}>;


export type ListsRunHousekeepingMutation = { runHousekeeping: { affected: number } };

export type ListsConflictsQueryVariables = Exact<{
  brandId: string;
  first?: number | null | undefined;
  after?: string | null | undefined;
  last?: number | null | undefined;
  before?: string | null | undefined;
}>;


export type ListsConflictsQuery = { brand: { id: string, subscriberConflicts: { totalCount: number, pageInfo: { hasNextPage: boolean, hasPreviousPage: boolean, startCursor: string | null, endCursor: string | null }, nodes: Array<{ email: string, listCount: number, listNames: Array<string> }> } } | null };

export type PublicBrandFieldsFragment = { name: string, logoUrl: string | null };

export type PublicListFormQueryVariables = Exact<{
  listToken: string;
}>;


export type PublicListFormQuery = { publicListForm: { listName: string, doubleOptIn: boolean, gdprEnabled: boolean, marketingPermission: string | null, whatToExpect: string | null, captchaProvider: CaptchaProvider, captchaSiteKey: string | null, brand: { name: string, logoUrl: string | null }, customFields: Array<{ name: string, type: CustomFieldType }> } | null };

export type PublicSubscribeMutationVariables = Exact<{
  input: PublicSubscribeInput;
}>;


export type PublicSubscribeMutation = { subscribe: { outcome: SubscribeOutcome, redirectUrl: string | null } };

export type PublicConfirmSubscriptionMutationVariables = Exact<{
  listToken: string;
  subscriberToken: string;
}>;


export type PublicConfirmSubscriptionMutation = { confirmSubscription: { ok: boolean, listName: string | null, redirectUrl: string | null, brand: { name: string, logoUrl: string | null } | null } };

export type PublicUnsubscribePreviewQueryVariables = Exact<{
  listToken: string;
  subscriberToken: string;
}>;


export type PublicUnsubscribePreviewQuery = { unsubscribePreview: { emailMasked: string, listName: string, alreadyUnsubscribed: boolean, appliesToAllLists: boolean, brand: { name: string, logoUrl: string | null } } | null };

export type PublicUnsubscribeMutationVariables = Exact<{
  listToken: string;
  subscriberToken: string;
}>;


export type PublicUnsubscribeMutation = { unsubscribe: { ok: boolean, redirectUrl: string | null } };

export type PublicPreferencesFieldsFragment = { emailMasked: string, brand: { name: string, logoUrl: string | null }, lists: Array<{ listToken: string, name: string, subscribed: boolean }> };

export type PublicPreferencesQueryVariables = Exact<{
  listToken: string;
  subscriberToken: string;
}>;


export type PublicPreferencesQuery = { preferences: { emailMasked: string, brand: { name: string, logoUrl: string | null }, lists: Array<{ listToken: string, name: string, subscribed: boolean }> } | null };

export type PublicSavePreferencesMutationVariables = Exact<{
  listToken: string;
  subscriberToken: string;
  subscribedLists: Array<string> | string;
}>;


export type PublicSavePreferencesMutation = { savePreferences: { emailMasked: string, brand: { name: string, logoUrl: string | null }, lists: Array<{ listToken: string, name: string, subscribed: boolean }> } };

export type PublicRequestDataDeletionMutationVariables = Exact<{
  listToken: string;
  email: string;
}>;


export type PublicRequestDataDeletionMutation = { requestDataDeletion: boolean };

export type PublicConfirmDataDeletionMutationVariables = Exact<{
  token: string;
}>;


export type PublicConfirmDataDeletionMutation = { confirmDataDeletion: boolean };

export type SegmentFieldsFragment = { id: string, name: string, subscriberCount: number, updatedAt: string | null, conditions: { nodes: Array<{ id: string, groupIndex: number, field: string, comparison: ConditionComparison, value: string | null }> } };

export type SegmentsForListQueryVariables = Exact<{
  listId: string;
  first?: number | null | undefined;
  after?: string | null | undefined;
}>;


export type SegmentsForListQuery = { list: { id: string, segments: { totalCount: number, pageInfo: { hasNextPage: boolean, endCursor: string | null }, nodes: Array<{ id: string, name: string, subscriberCount: number, updatedAt: string | null, conditions: { nodes: Array<{ id: string, groupIndex: number, field: string, comparison: ConditionComparison, value: string | null }> } }> } } | null };

export type SegmentsDetailQueryVariables = Exact<{
  id: string;
}>;


export type SegmentsDetailQuery = { segment: { id: string, name: string, subscriberCount: number, updatedAt: string | null, availableFields: Array<{ key: string, label: string, kind: SegmentFieldKind, custom: boolean }>, conditions: { nodes: Array<{ id: string, groupIndex: number, field: string, comparison: ConditionComparison, value: string | null }> } } | null };

export type SegmentsCreateMutationVariables = Exact<{
  input: CreateSegmentInput;
}>;


export type SegmentsCreateMutation = { createSegment: { id: string, name: string } };

export type SegmentsUpdateMutationVariables = Exact<{
  id: string;
  input: UpdateSegmentInput;
}>;


export type SegmentsUpdateMutation = { updateSegment: { id: string, name: string, subscriberCount: number, updatedAt: string | null, conditions: { nodes: Array<{ id: string, groupIndex: number, field: string, comparison: ConditionComparison, value: string | null }> } } };

export type SegmentsDeleteMutationVariables = Exact<{
  id: string;
}>;


export type SegmentsDeleteMutation = { deleteSegment: boolean };

export type SubscriberRowFieldsFragment = { id: string, email: string, name: string | null, status: SubscriberStatus, joinedAt: string | null, country: string | null, source: SubscriberSource };

export type SubscriberDetailFieldsFragment = { id: string, email: string, name: string | null, status: SubscriberStatus, joinedAt: string | null, updatedAt: string | null, ip: string | null, country: string | null, referrer: string | null, notes: string | null, gdprConsent: boolean, source: SubscriberSource, softBounceCount: number, customFields: Array<{ name: string, type: CustomFieldType, value: string | null }> };

export type SubscribersPageQueryVariables = Exact<{
  listId: string;
  first?: number | null | undefined;
  after?: string | null | undefined;
  last?: number | null | undefined;
  before?: string | null | undefined;
  status?: SubscriberStatusFilter | null | undefined;
  search?: string | null | undefined;
}>;


export type SubscribersPageQuery = { list: { id: string, subscribers: { totalCount: number, pageInfo: { hasNextPage: boolean, hasPreviousPage: boolean, startCursor: string | null, endCursor: string | null }, nodes: Array<{ id: string, email: string, name: string | null, status: SubscriberStatus, joinedAt: string | null, country: string | null, source: SubscriberSource }> } } | null };

export type SubscribersDetailQueryVariables = Exact<{
  id: string;
}>;


export type SubscribersDetailQuery = { subscriber: { id: string, email: string, name: string | null, status: SubscriberStatus, joinedAt: string | null, updatedAt: string | null, ip: string | null, country: string | null, referrer: string | null, notes: string | null, gdprConsent: boolean, source: SubscriberSource, softBounceCount: number, customFields: Array<{ name: string, type: CustomFieldType, value: string | null }> } | null };

export type SubscribersAddMutationVariables = Exact<{
  listId: string;
  input: AddSubscriberInput;
}>;


export type SubscribersAddMutation = { addSubscriber: { id: string, email: string, name: string | null, status: SubscriberStatus, joinedAt: string | null, country: string | null, source: SubscriberSource } };

export type SubscribersUpdateMutationVariables = Exact<{
  id: string;
  input: UpdateSubscriberInput;
}>;


export type SubscribersUpdateMutation = { updateSubscriber: { id: string, email: string, name: string | null, status: SubscriberStatus, joinedAt: string | null, updatedAt: string | null, ip: string | null, country: string | null, referrer: string | null, notes: string | null, gdprConsent: boolean, source: SubscriberSource, softBounceCount: number, customFields: Array<{ name: string, type: CustomFieldType, value: string | null }> } };

export type SubscribersUnsubscribeMutationVariables = Exact<{
  id: string;
}>;


export type SubscribersUnsubscribeMutation = { unsubscribeSubscriber: { id: string, email: string, name: string | null, status: SubscriberStatus, joinedAt: string | null, updatedAt: string | null, ip: string | null, country: string | null, referrer: string | null, notes: string | null, gdprConsent: boolean, source: SubscriberSource, softBounceCount: number, customFields: Array<{ name: string, type: CustomFieldType, value: string | null }> } };

export type SubscribersResubscribeMutationVariables = Exact<{
  id: string;
}>;


export type SubscribersResubscribeMutation = { resubscribeSubscriber: { id: string, email: string, name: string | null, status: SubscriberStatus, joinedAt: string | null, updatedAt: string | null, ip: string | null, country: string | null, referrer: string | null, notes: string | null, gdprConsent: boolean, source: SubscriberSource, softBounceCount: number, customFields: Array<{ name: string, type: CustomFieldType, value: string | null }> } };

export type SubscribersDeleteMutationVariables = Exact<{
  id: string;
}>;


export type SubscribersDeleteMutation = { deleteSubscriber: boolean };

export type SubscribersBulkMutationVariables = Exact<{
  listId: string;
  ids: Array<string> | string;
  action: BulkSubscriberAction;
}>;


export type SubscribersBulkMutation = { bulkSubscribers: { affected: number } };

export type TemplateCardFieldsFragment = { id: string, name: string, previewUrl: string, updatedAt: string | null };

export type TemplatesGalleryQueryVariables = Exact<{
  brandId: string;
  first?: number | null | undefined;
  after?: string | null | undefined;
  last?: number | null | undefined;
  before?: string | null | undefined;
  search?: string | null | undefined;
}>;


export type TemplatesGalleryQuery = { brand: { id: string, name: string, templates: { totalCount: number, nodes: Array<{ id: string, name: string, previewUrl: string, updatedAt: string | null }>, pageInfo: { hasNextPage: boolean, hasPreviousPage: boolean, startCursor: string | null, endCursor: string | null } } } | null };

export type TemplatesEditorQueryVariables = Exact<{
  id: string;
}>;


export type TemplatesEditorQuery = { template: { id: string, name: string, html: string | null, plainText: string | null, format: EmailFormat, templateJson: unknown, fromName: string | null, fromEmail: string | null, replyTo: string | null, brand: { id: string, name: string, fromName: string | null, fromEmail: string | null } } | null };

export type TemplatesBrandDefaultsQueryVariables = Exact<{
  brandId: string;
}>;


export type TemplatesBrandDefaultsQuery = { brand: { id: string, fromName: string | null, fromEmail: string | null, replyTo: string | null } | null };

export type TemplatesCreateMutationVariables = Exact<{
  brandId: string;
  input: CreateTemplateInput;
}>;


export type TemplatesCreateMutation = { createTemplate: { id: string } };

export type TemplatesRenameMutationVariables = Exact<{
  id: string;
  input: UpdateTemplateInput;
}>;


export type TemplatesRenameMutation = { updateTemplate: { id: string, name: string } };

export type TemplatesUpdateContentMutationVariables = Exact<{
  id: string;
  content: EmailContentInput;
}>;


export type TemplatesUpdateContentMutation = { updateTemplateContent: { id: string, updatedAt: string | null } };

export type TemplatesDuplicateMutationVariables = Exact<{
  id: string;
}>;


export type TemplatesDuplicateMutation = { duplicateTemplate: { id: string } };

export type TemplatesDeleteMutationVariables = Exact<{
  id: string;
}>;


export type TemplatesDeleteMutation = { deleteTemplate: boolean };

export type TemplatesUseInCampaignMutationVariables = Exact<{
  brandId: string;
  input: CreateCampaignInput;
}>;


export type TemplatesUseInCampaignMutation = { createCampaign: { id: string } };

export const ApiKeyFieldsFragmentDoc = `
    fragment ApiKeyFields on ApiKey {
  id
  name
  prefix
  brandIds
  brands {
    id
    name
  }
  scopes
  createdAt
  expiresAt
  lastUsedAt
  revokedAt
  active
}
    `;
export const TeamMemberFieldsFragmentDoc = `
    fragment TeamMemberFields on TeamMember {
  id
  name
  email
  twoFactorEnabled
  brandIds
  brands {
    id
    name
  }
  scopes
}
    `;
export const AccountMeFieldsFragmentDoc = `
    fragment AccountMeFields on Me {
  id
  name
  email
  company
  timezone
  language
  kind
  twoFactorEnabled
  sendRate
  strictDelete
  ses {
    endpoint
    region
    accessKeyConfigured
    keysStored
    sendQuota {
      max24HourSend
      maxSendRate
      sentLast24Hours
    }
  }
}
    `;
export const AutomationRuleFieldsFragmentDoc = `
    fragment AutomationRuleFields on Rule {
  id
  trigger
  action
  notificationEmail
  webhookUrl
  enabled
  list {
    id
    name
  }
  autoresponder {
    id
    name
  }
  form {
    id
    name
  }
}
    `;
export const AutoresponderEmailSummaryFieldsFragmentDoc = `
    fragment AutoresponderEmailSummaryFields on AutoresponderEmail {
  id
  subject
  delayAmount
  delayUnit
  enabled
  recipients
  previewUrl
}
    `;
export const BrandSettingsFieldsFragmentDoc = `
    fragment BrandSettingsFields on Brand {
  id
  name
  fromName
  fromEmail
  replyTo
  logoUrl
  queryString
  trackOpens
  trackClicks
  defaultDoubleOptIn
  hideListsFromPreferences
  allowedAttachments
  testEmailPrefix
  gdprOnly
  gdprOnlyAutoresponders
  gdprOptions
  captchaProvider
  captchaProviderSetting
  captchaSiteKey
  captchaSecretSet
  customDomain
  customDomainProtocol
  customDomainEnabled
  sesIdentityStatus
  smtp {
    host
    port
    security
    username
    passwordSet
  }
  quota {
    allocated
    used
    resetDay
    nextResetAt
  }
  sendMethod
  sesSetupStatus {
    state
    configurationSet
    topicArn
    webhookUrl
    eventTypes
    subscriptionConfirmed
    error
  }
}
    `;
export const CampaignRowFieldsFragmentDoc = `
    fragment CampaignRowFields on Campaign {
  id
  title
  subject
  label
  status
  recipients
  toSend
  scheduledAt
  sentAt
  createdAt
  timezone
  stats {
    recipients
    opensTracked
    openRate
    clickRate
    uniqueOpens
    uniqueClicks
  }
}
    `;
export const CampaignAttachmentFieldsFragmentDoc = `
    fragment CampaignAttachmentFields on Attachment {
  filename
  size
  url
}
    `;
export const CampaignEditFieldsFragmentDoc = `
    fragment CampaignEditFields on Campaign {
  id
  title
  label
  subject
  fromName
  fromEmail
  replyTo
  status
  html
  plainText
  format
  templateJson
  queryString
  trackOpens
  trackClicks
  scheduledAt
  timezone
  ignoreLinkChecks
  previewUrl
  attachments {
    ...CampaignAttachmentFields
  }
  audience {
    lists(first: 100) {
      nodes {
        id
      }
    }
    excludedLists(first: 100) {
      nodes {
        id
      }
    }
    segments(first: 100) {
      nodes {
        id
      }
    }
    excludedSegments(first: 100) {
      nodes {
        id
      }
    }
  }
}
    fragment CampaignAttachmentFields on Attachment {
  filename
  size
  url
}`;
export const ReportPageInfoFragmentDoc = `
    fragment ReportPageInfo on PageInfo {
  hasNextPage
  hasPreviousPage
  startCursor
  endCursor
}
    `;
export const ReportEngagementPageFragmentDoc = `
    fragment ReportEngagementPage on RecipientEngagementConnection {
  totalCount
  pageInfo {
    ...ReportPageInfo
  }
  nodes {
    subscriberId
    email
    name
    firstAt
    lastAt
    count
  }
}
    fragment ReportPageInfo on PageInfo {
  hasNextPage
  hasPreviousPage
  startCursor
  endCursor
}`;
export const ReportDeliveryPageFragmentDoc = `
    fragment ReportDeliveryPage on DeliveryRecipientConnection {
  totalCount
  pageInfo {
    ...ReportPageInfo
  }
  nodes {
    subscriberId
    email
    name
    at
    detail
    bounceType
  }
}
    fragment ReportPageInfo on PageInfo {
  hasNextPage
  hasPreviousPage
  startCursor
  endCursor
}`;
export const MediaAssetFieldsFragmentDoc = `
    fragment MediaAssetFields on MediaAsset {
  id
  url
  thumbnailUrl
  filename
  mimeType
  size
  width
  height
  alt
}
    `;
export const PersonalizationFieldsFragmentDoc = `
    fragment PersonalizationFields on Personalization {
  syntax
  mergeTags {
    label
    value
    group
    sample
    description
  }
  logicTags {
    label
    open
    close
    group
    description
  }
  displayConditions {
    label
    before
    after
    group
    description
  }
}
    `;
export const ContentVersionSummaryFragmentDoc = `
    fragment ContentVersionSummary on ContentVersion {
  id
  createdAt
  isAutomatic
  label
  author {
    id
    name
  }
}
    `;
export const FormSummaryFieldsFragmentDoc = `
    fragment FormSummaryFields on Form {
  id
  name
  subscribeMode
  submissionCount
  createdAt
  updatedAt
  list {
    id
    name
  }
}
    `;
export const FormFieldDefFieldsFragmentDoc = `
    fragment FormFieldDefFields on FormField {
  name
  label
  kind
  required
  hint
  placeholder
  syncToList
  options {
    value
    label
  }
}
    `;
export const FormDetailFieldsFragmentDoc = `
    fragment FormDetailFields on Form {
  ...FormSummaryFields
  fields {
    ...FormFieldDefFields
  }
}
    fragment FormFieldDefFields on FormField {
  name
  label
  kind
  required
  hint
  placeholder
  syncToList
  options {
    value
    label
  }
}
fragment FormSummaryFields on Form {
  id
  name
  subscribeMode
  submissionCount
  createdAt
  updatedAt
  list {
    id
    name
  }
}`;
export const FormSubmissionFieldsFragmentDoc = `
    fragment FormSubmissionFields on FormSubmission {
  id
  email
  name
  locale
  fields
  message
  pageUrl
  referrer
  utm
  country
  outcome
  createdAt
  consent {
    processing
    marketing
    givenAt
    text
  }
  subscriber {
    id
    list {
      id
    }
  }
}
    `;
export const ImportJobFieldsFragmentDoc = `
    fragment ImportJobFields on ImportJob {
  id
  mode
  status
  filename
  totalRows
  processedRows
  affected
  skipped
  error
  skippedRowsUrl
  startedAt
  finishedAt
}
    `;
export const ListCountsFieldsFragmentDoc = `
    fragment ListCountsFields on ListCounts {
  active
  unconfirmed
  unsubscribed
  bounced
  softBounced
  complained
  total
}
    `;
export const PublicBrandFieldsFragmentDoc = `
    fragment PublicBrandFields on PublicBrand {
  name
  logoUrl
}
    `;
export const PublicPreferencesFieldsFragmentDoc = `
    fragment PublicPreferencesFields on Preferences {
  emailMasked
  brand {
    ...PublicBrandFields
  }
  lists {
    listToken
    name
    subscribed
  }
}
    fragment PublicBrandFields on PublicBrand {
  name
  logoUrl
}`;
export const SegmentFieldsFragmentDoc = `
    fragment SegmentFields on Segment {
  id
  name
  subscriberCount
  updatedAt
  conditions(first: 200) {
    nodes {
      id
      groupIndex
      field
      comparison
      value
    }
  }
}
    `;
export const SubscriberRowFieldsFragmentDoc = `
    fragment SubscriberRowFields on Subscriber {
  id
  email
  name
  status
  joinedAt
  country
  source
}
    `;
export const SubscriberDetailFieldsFragmentDoc = `
    fragment SubscriberDetailFields on Subscriber {
  id
  email
  name
  status
  joinedAt
  updatedAt
  ip
  country
  referrer
  notes
  gdprConsent
  source
  softBounceCount
  customFields {
    name
    type
    value
  }
}
    `;
export const TemplateCardFieldsFragmentDoc = `
    fragment TemplateCardFields on Template {
  id
  name
  previewUrl
  updatedAt
}
    `;
export const AccessApiKeysDocument = `
    query AccessApiKeys($first: Int, $after: String, $last: Int, $before: String) {
  me {
    id
    apiKeys(first: $first, after: $after, last: $last, before: $before) {
      totalCount
      pageInfo {
        hasNextPage
        hasPreviousPage
        startCursor
        endCursor
      }
      nodes {
        ...ApiKeyFields
      }
    }
  }
}
    fragment ApiKeyFields on ApiKey {
  id
  name
  prefix
  brandIds
  brands {
    id
    name
  }
  scopes
  createdAt
  expiresAt
  lastUsedAt
  revokedAt
  active
}`;
export const AccessCreateApiKeyDocument = `
    mutation AccessCreateApiKey($input: ApiKeyInput!) {
  createApiKey(input: $input) {
    key
    apiKey {
      ...ApiKeyFields
    }
  }
}
    fragment ApiKeyFields on ApiKey {
  id
  name
  prefix
  brandIds
  brands {
    id
    name
  }
  scopes
  createdAt
  expiresAt
  lastUsedAt
  revokedAt
  active
}`;
export const AccessUpdateApiKeyDocument = `
    mutation AccessUpdateApiKey($id: ApiKeyId!, $input: ApiKeyInput!) {
  updateApiKey(id: $id, input: $input) {
    ...ApiKeyFields
  }
}
    fragment ApiKeyFields on ApiKey {
  id
  name
  prefix
  brandIds
  brands {
    id
    name
  }
  scopes
  createdAt
  expiresAt
  lastUsedAt
  revokedAt
  active
}`;
export const AccessRevokeApiKeyDocument = `
    mutation AccessRevokeApiKey($id: ApiKeyId!) {
  revokeApiKey(id: $id) {
    ...ApiKeyFields
  }
}
    fragment ApiKeyFields on ApiKey {
  id
  name
  prefix
  brandIds
  brands {
    id
    name
  }
  scopes
  createdAt
  expiresAt
  lastUsedAt
  revokedAt
  active
}`;
export const AccessTeamMembersDocument = `
    query AccessTeamMembers($first: Int, $after: String, $last: Int, $before: String) {
  me {
    id
    teamMembers(first: $first, after: $after, last: $last, before: $before) {
      totalCount
      pageInfo {
        hasNextPage
        hasPreviousPage
        startCursor
        endCursor
      }
      nodes {
        ...TeamMemberFields
      }
    }
  }
}
    fragment TeamMemberFields on TeamMember {
  id
  name
  email
  twoFactorEnabled
  brandIds
  brands {
    id
    name
  }
  scopes
}`;
export const AccessCreateTeamMemberDocument = `
    mutation AccessCreateTeamMember($input: TeamMemberInput!) {
  createTeamMember(input: $input) {
    ...TeamMemberFields
  }
}
    fragment TeamMemberFields on TeamMember {
  id
  name
  email
  twoFactorEnabled
  brandIds
  brands {
    id
    name
  }
  scopes
}`;
export const AccessUpdateTeamMemberDocument = `
    mutation AccessUpdateTeamMember($id: UserId!, $input: UpdateTeamMemberInput!) {
  updateTeamMember(id: $id, input: $input) {
    ...TeamMemberFields
  }
}
    fragment TeamMemberFields on TeamMember {
  id
  name
  email
  twoFactorEnabled
  brandIds
  brands {
    id
    name
  }
  scopes
}`;
export const AccessDeleteTeamMemberDocument = `
    mutation AccessDeleteTeamMember($id: UserId!) {
  deleteTeamMember(id: $id)
}
    `;
export const AccountMeDocument = `
    query AccountMe {
  me {
    ...AccountMeFields
  }
}
    fragment AccountMeFields on Me {
  id
  name
  email
  company
  timezone
  language
  kind
  twoFactorEnabled
  sendRate
  strictDelete
  ses {
    endpoint
    region
    accessKeyConfigured
    keysStored
    sendQuota {
      max24HourSend
      maxSendRate
      sentLast24Hours
    }
  }
}`;
export const AccountUpdateProfileDocument = `
    mutation AccountUpdateProfile($input: UpdateProfileInput!) {
  updateProfile(input: $input) {
    ...AccountMeFields
  }
}
    fragment AccountMeFields on Me {
  id
  name
  email
  company
  timezone
  language
  kind
  twoFactorEnabled
  sendRate
  strictDelete
  ses {
    endpoint
    region
    accessKeyConfigured
    keysStored
    sendQuota {
      max24HourSend
      maxSendRate
      sentLast24Hours
    }
  }
}`;
export const AccountChangePasswordDocument = `
    mutation AccountChangePassword($input: ChangePasswordInput!) {
  changePassword(input: $input)
}
    `;
export const AccountBeginTotpEnrollmentDocument = `
    mutation AccountBeginTotpEnrollment {
  beginTotpEnrollment {
    secret
    otpauthUrl
    qrSvg
  }
}
    `;
export const AccountConfirmTotpDocument = `
    mutation AccountConfirmTotp($code: String!) {
  confirmTotp(code: $code) {
    ...AccountMeFields
  }
}
    fragment AccountMeFields on Me {
  id
  name
  email
  company
  timezone
  language
  kind
  twoFactorEnabled
  sendRate
  strictDelete
  ses {
    endpoint
    region
    accessKeyConfigured
    keysStored
    sendQuota {
      max24HourSend
      maxSendRate
      sentLast24Hours
    }
  }
}`;
export const AccountDisableTotpDocument = `
    mutation AccountDisableTotp($code: String!) {
  disableTotp(code: $code) {
    ...AccountMeFields
  }
}
    fragment AccountMeFields on Me {
  id
  name
  email
  company
  timezone
  language
  kind
  twoFactorEnabled
  sendRate
  strictDelete
  ses {
    endpoint
    region
    accessKeyConfigured
    keysStored
    sendQuota {
      max24HourSend
      maxSendRate
      sentLast24Hours
    }
  }
}`;
export const AccountSessionsDocument = `
    query AccountSessions($first: Int, $after: String) {
  sessions(first: $first, after: $after) {
    nodes {
      id
      createdAt
      lastSeenAt
      expiresAt
      ip
      userAgent
      current
    }
    pageInfo {
      hasNextPage
      endCursor
    }
    totalCount
  }
}
    `;
export const AccountRevokeSessionDocument = `
    mutation AccountRevokeSession($id: SessionId!) {
  revokeSession(id: $id)
}
    `;
export const AccountRevokeOtherSessionsDocument = `
    mutation AccountRevokeOtherSessions {
  revokeOtherSessions
}
    `;
export const AccountUpdateSesCredentialsDocument = `
    mutation AccountUpdateSesCredentials($input: SesCredentialsInput!) {
  updateSesCredentials(input: $input) {
    ...AccountMeFields
  }
}
    fragment AccountMeFields on Me {
  id
  name
  email
  company
  timezone
  language
  kind
  twoFactorEnabled
  sendRate
  strictDelete
  ses {
    endpoint
    region
    accessKeyConfigured
    keysStored
    sendQuota {
      max24HourSend
      maxSendRate
      sentLast24Hours
    }
  }
}`;
export const AccountResetSchedulerLockDocument = `
    mutation AccountResetSchedulerLock {
  resetSchedulerLock
}
    `;
export const LoginDocument = `
    mutation Login($input: LoginInput!) {
  login(input: $input) {
    status
    me {
      id
      brandScope
    }
  }
}
    `;
export const VerifyTwoFactorDocument = `
    mutation VerifyTwoFactor($code: String!) {
  verifyTwoFactor(code: $code) {
    status
    me {
      id
      brandScope
    }
  }
}
    `;
export const RequestPasswordResetDocument = `
    mutation RequestPasswordReset($email: String!) {
  requestPasswordReset(email: $email)
}
    `;
export const ResetPasswordDocument = `
    mutation ResetPassword($token: String!, $password: String!) {
  resetPassword(token: $token, password: $password)
}
    `;
export const AutomationOverviewDocument = `
    query AutomationOverview($brandId: BrandId!) {
  brand(id: $brandId) {
    id
    rules(first: 200) {
      totalCount
      nodes {
        ...AutomationRuleFields
      }
    }
    autoresponders(first: 200) {
      totalCount
      nodes {
        id
        name
        type
        customField
        list {
          id
          name
        }
        emails(first: 50) {
          totalCount
          nodes {
            id
            enabled
          }
        }
      }
    }
    lists(first: 500) {
      nodes {
        id
        name
      }
    }
  }
}
    fragment AutomationRuleFields on Rule {
  id
  trigger
  action
  notificationEmail
  webhookUrl
  enabled
  list {
    id
    name
  }
  autoresponder {
    id
    name
  }
  form {
    id
    name
  }
}`;
export const AutomationCreateRuleDocument = `
    mutation AutomationCreateRule($brandId: BrandId!, $input: RuleInput!) {
  createRule(brandId: $brandId, input: $input) {
    ...AutomationRuleFields
  }
}
    fragment AutomationRuleFields on Rule {
  id
  trigger
  action
  notificationEmail
  webhookUrl
  enabled
  list {
    id
    name
  }
  autoresponder {
    id
    name
  }
  form {
    id
    name
  }
}`;
export const AutomationUpdateRuleDocument = `
    mutation AutomationUpdateRule($id: RuleId!, $input: RuleInput!) {
  updateRule(id: $id, input: $input) {
    ...AutomationRuleFields
  }
}
    fragment AutomationRuleFields on Rule {
  id
  trigger
  action
  notificationEmail
  webhookUrl
  enabled
  list {
    id
    name
  }
  autoresponder {
    id
    name
  }
  form {
    id
    name
  }
}`;
export const AutomationSetRuleEnabledDocument = `
    mutation AutomationSetRuleEnabled($id: RuleId!, $enabled: Boolean!) {
  setRuleEnabled(id: $id, enabled: $enabled) {
    id
    enabled
  }
}
    `;
export const AutomationDeleteRuleDocument = `
    mutation AutomationDeleteRule($id: RuleId!) {
  deleteRule(id: $id)
}
    `;
export const AutorespondersForListDocument = `
    query AutorespondersForList($listId: ListId!, $first: Int, $after: String) {
  list(id: $listId) {
    id
    customFields {
      name
      type
    }
    autoresponders(first: $first, after: $after) {
      totalCount
      pageInfo {
        hasNextPage
        endCursor
      }
      nodes {
        id
        name
        type
        customField
        emails(first: 100) {
          totalCount
          nodes {
            ...AutoresponderEmailSummaryFields
          }
        }
      }
    }
  }
}
    fragment AutoresponderEmailSummaryFields on AutoresponderEmail {
  id
  subject
  delayAmount
  delayUnit
  enabled
  recipients
  previewUrl
}`;
export const AutorespondersEmailDocument = `
    query AutorespondersEmail($id: AresEmailId!) {
  autoresponderEmail(id: $id) {
    id
    subject
    fromName
    fromEmail
    replyTo
    html
    plainText
    format
    templateJson
    delayAmount
    delayUnit
    timezone
    enabled
    trackOpens
    trackClicks
    recipients
    previewUrl
    segments(first: 100) {
      nodes {
        id
        name
      }
    }
    excludedSegments(first: 100) {
      nodes {
        id
        name
      }
    }
    attachments {
      filename
      size
      url
    }
    autoresponder {
      id
      name
      type
      list {
        id
        name
        brand {
          id
          fromName
          fromEmail
          replyTo
        }
        segments(first: 100) {
          nodes {
            id
            name
          }
        }
      }
    }
  }
}
    `;
export const AutorespondersCreateDocument = `
    mutation AutorespondersCreate($input: CreateAutoresponderInput!) {
  createAutoresponder(input: $input) {
    id
    name
  }
}
    `;
export const AutorespondersRenameDocument = `
    mutation AutorespondersRename($id: AutoresponderId!, $name: String!) {
  renameAutoresponder(id: $id, name: $name) {
    id
    name
  }
}
    `;
export const AutorespondersDeleteDocument = `
    mutation AutorespondersDelete($id: AutoresponderId!) {
  deleteAutoresponder(id: $id)
}
    `;
export const AutorespondersCreateEmailDocument = `
    mutation AutorespondersCreateEmail($autoresponderId: AutoresponderId!, $input: AutoresponderEmailInput!) {
  createAutoresponderEmail(autoresponderId: $autoresponderId, input: $input) {
    id
  }
}
    `;
export const AutorespondersUpdateEmailDocument = `
    mutation AutorespondersUpdateEmail($id: AresEmailId!, $input: AutoresponderEmailInput!) {
  updateAutoresponderEmail(id: $id, input: $input) {
    id
    subject
    fromName
    fromEmail
    replyTo
    delayAmount
    delayUnit
    timezone
    trackOpens
    trackClicks
  }
}
    `;
export const AutorespondersUpdateEmailContentDocument = `
    mutation AutorespondersUpdateEmailContent($id: AresEmailId!, $content: EmailContentInput!) {
  updateAutoresponderEmailContent(id: $id, content: $content) {
    id
  }
}
    `;
export const AutorespondersSetEmailEnabledDocument = `
    mutation AutorespondersSetEmailEnabled($id: AresEmailId!, $enabled: Boolean!) {
  setAutoresponderEmailEnabled(id: $id, enabled: $enabled) {
    id
    enabled
  }
}
    `;
export const AutorespondersDuplicateEmailDocument = `
    mutation AutorespondersDuplicateEmail($id: AresEmailId!) {
  duplicateAutoresponderEmail(id: $id) {
    id
  }
}
    `;
export const AutorespondersDeleteEmailDocument = `
    mutation AutorespondersDeleteEmail($id: AresEmailId!) {
  deleteAutoresponderEmail(id: $id)
}
    `;
export const AutorespondersUploadAttachmentDocument = `
    mutation AutorespondersUploadAttachment($id: AresEmailId!, $file: Upload!) {
  uploadAutoresponderAttachment(id: $id, file: $file) {
    filename
    size
    url
  }
}
    `;
export const AutorespondersDeleteAttachmentDocument = `
    mutation AutorespondersDeleteAttachment($id: AresEmailId!, $filename: String!) {
  deleteAutoresponderAttachment(id: $id, filename: $filename) {
    filename
    size
    url
  }
}
    `;
export const BrandsOverviewDocument = `
    query BrandsOverview {
  brands(first: 200) {
    totalCount
    nodes {
      id
      name
      fromName
      fromEmail
      logoUrl
      stats {
        listCount
        subscriberCount
        campaignCount
        sentLast30Days
      }
    }
  }
}
    `;
export const BrandsCreateDocument = `
    mutation BrandsCreate($input: BrandInput!) {
  createBrand(input: $input) {
    id
    name
  }
}
    `;
export const BrandsDuplicateDocument = `
    mutation BrandsDuplicate($id: BrandId!) {
  duplicateBrand(id: $id) {
    id
    name
  }
}
    `;
export const BrandsDeleteDocument = `
    mutation BrandsDelete($id: BrandId!) {
  deleteBrand(id: $id)
}
    `;
export const BrandSettingsDocument = `
    query BrandSettings($id: BrandId!) {
  brand(id: $id) {
    ...BrandSettingsFields
  }
}
    fragment BrandSettingsFields on Brand {
  id
  name
  fromName
  fromEmail
  replyTo
  logoUrl
  queryString
  trackOpens
  trackClicks
  defaultDoubleOptIn
  hideListsFromPreferences
  allowedAttachments
  testEmailPrefix
  gdprOnly
  gdprOnlyAutoresponders
  gdprOptions
  captchaProvider
  captchaProviderSetting
  captchaSiteKey
  captchaSecretSet
  customDomain
  customDomainProtocol
  customDomainEnabled
  sesIdentityStatus
  smtp {
    host
    port
    security
    username
    passwordSet
  }
  quota {
    allocated
    used
    resetDay
    nextResetAt
  }
  sendMethod
  sesSetupStatus {
    state
    configurationSet
    topicArn
    webhookUrl
    eventTypes
    subscriptionConfirmed
    error
  }
}`;
export const BrandSettingsUpdateDocument = `
    mutation BrandSettingsUpdate($id: BrandId!, $input: BrandInput!) {
  updateBrand(id: $id, input: $input) {
    ...BrandSettingsFields
  }
}
    fragment BrandSettingsFields on Brand {
  id
  name
  fromName
  fromEmail
  replyTo
  logoUrl
  queryString
  trackOpens
  trackClicks
  defaultDoubleOptIn
  hideListsFromPreferences
  allowedAttachments
  testEmailPrefix
  gdprOnly
  gdprOnlyAutoresponders
  gdprOptions
  captchaProvider
  captchaProviderSetting
  captchaSiteKey
  captchaSecretSet
  customDomain
  customDomainProtocol
  customDomainEnabled
  sesIdentityStatus
  smtp {
    host
    port
    security
    username
    passwordSet
  }
  quota {
    allocated
    used
    resetDay
    nextResetAt
  }
  sendMethod
  sesSetupStatus {
    state
    configurationSet
    topicArn
    webhookUrl
    eventTypes
    subscriptionConfirmed
    error
  }
}`;
export const BrandSettingsUploadLogoDocument = `
    mutation BrandSettingsUploadLogo($id: BrandId!, $file: Upload!) {
  uploadBrandLogo(id: $id, file: $file) {
    id
    logoUrl
  }
}
    `;
export const BrandSettingsDeleteLogoDocument = `
    mutation BrandSettingsDeleteLogo($id: BrandId!) {
  deleteBrandLogo(id: $id) {
    id
    logoUrl
  }
}
    `;
export const BrandSettingsVerifySesDocument = `
    mutation BrandSettingsVerifySes($brandId: BrandId!) {
  verifySesIdentity(brandId: $brandId)
}
    `;
export const BrandTeamDocument = `
    query BrandTeam($id: BrandId!, $first: Int, $after: String, $last: Int, $before: String) {
  brand(id: $id) {
    id
    team(first: $first, after: $after, last: $last, before: $before) {
      totalCount
      pageInfo {
        hasNextPage
        hasPreviousPage
        startCursor
        endCursor
      }
      nodes {
        id
        name
        email
        twoFactorEnabled
        scopes
      }
    }
  }
}
    `;
export const BrandSetupSesEventsDocument = `
    mutation BrandSetupSesEvents($brandId: BrandId!) {
  setupSesEvents(brandId: $brandId) {
    state
    configurationSet
    topicArn
    webhookUrl
    eventTypes
    subscriptionConfirmed
    error
  }
}
    `;
export const CampaignListDocument = `
    query CampaignList($brandId: BrandId!, $first: Int, $after: String, $last: Int, $before: String, $status: CampaignStatus, $search: String) {
  brand(id: $brandId) {
    id
    name
    campaigns(
      first: $first
      after: $after
      last: $last
      before: $before
      status: $status
      search: $search
    ) {
      totalCount
      pageInfo {
        hasNextPage
        hasPreviousPage
        startCursor
        endCursor
      }
      edges {
        cursor
        node {
          ...CampaignRowFields
        }
      }
    }
  }
}
    fragment CampaignRowFields on Campaign {
  id
  title
  subject
  label
  status
  recipients
  toSend
  scheduledAt
  sentAt
  createdAt
  timezone
  stats {
    recipients
    opensTracked
    openRate
    clickRate
    uniqueOpens
    uniqueClicks
  }
}`;
export const CampaignNewDefaultsDocument = `
    query CampaignNewDefaults($brandId: BrandId!) {
  brand(id: $brandId) {
    id
    name
    fromName
    fromEmail
    replyTo
    templates(first: 100) {
      nodes {
        id
        name
      }
    }
  }
}
    `;
export const CampaignCreateDocument = `
    mutation CampaignCreate($brandId: BrandId!, $input: CreateCampaignInput!) {
  createCampaign(brandId: $brandId, input: $input) {
    id
  }
}
    `;
export const CampaignDuplicateDocument = `
    mutation CampaignDuplicate($id: CampaignId!) {
  duplicateCampaign(id: $id) {
    id
    title
  }
}
    `;
export const CampaignDeleteDocument = `
    mutation CampaignDelete($id: CampaignId!) {
  deleteCampaign(id: $id)
}
    `;
export const CampaignEditDocument = `
    query CampaignEdit($id: CampaignId!) {
  campaign(id: $id) {
    ...CampaignEditFields
    brand {
      id
      name
    }
  }
}
    fragment CampaignAttachmentFields on Attachment {
  filename
  size
  url
}
fragment CampaignEditFields on Campaign {
  id
  title
  label
  subject
  fromName
  fromEmail
  replyTo
  status
  html
  plainText
  format
  templateJson
  queryString
  trackOpens
  trackClicks
  scheduledAt
  timezone
  ignoreLinkChecks
  previewUrl
  attachments {
    ...CampaignAttachmentFields
  }
  audience {
    lists(first: 100) {
      nodes {
        id
      }
    }
    excludedLists(first: 100) {
      nodes {
        id
      }
    }
    segments(first: 100) {
      nodes {
        id
      }
    }
    excludedSegments(first: 100) {
      nodes {
        id
      }
    }
  }
}`;
export const CampaignAudienceOptionsDocument = `
    query CampaignAudienceOptions($brandId: BrandId!) {
  brand(id: $brandId) {
    id
    lists(first: 200, includeHidden: true) {
      nodes {
        id
        name
        counts {
          active
        }
      }
    }
    segments(first: 200) {
      nodes {
        id
        name
        subscriberCount
        list {
          id
          name
        }
      }
    }
  }
}
    `;
export const CampaignAudienceSizeDocument = `
    query CampaignAudienceSize($brandId: BrandId!, $audience: AudienceInput!) {
  audienceSize(brandId: $brandId, audience: $audience)
}
    `;
export const CampaignLinkCheckDocument = `
    query CampaignLinkCheck($id: CampaignId!) {
  checkCampaignLinks(id: $id) {
    url
    state
    httpStatus
  }
}
    `;
export const CampaignUpdateDocument = `
    mutation CampaignUpdate($id: CampaignId!, $input: UpdateCampaignInput!) {
  updateCampaign(id: $id, input: $input) {
    ...CampaignEditFields
  }
}
    fragment CampaignAttachmentFields on Attachment {
  filename
  size
  url
}
fragment CampaignEditFields on Campaign {
  id
  title
  label
  subject
  fromName
  fromEmail
  replyTo
  status
  html
  plainText
  format
  templateJson
  queryString
  trackOpens
  trackClicks
  scheduledAt
  timezone
  ignoreLinkChecks
  previewUrl
  attachments {
    ...CampaignAttachmentFields
  }
  audience {
    lists(first: 100) {
      nodes {
        id
      }
    }
    excludedLists(first: 100) {
      nodes {
        id
      }
    }
    segments(first: 100) {
      nodes {
        id
      }
    }
    excludedSegments(first: 100) {
      nodes {
        id
      }
    }
  }
}`;
export const CampaignUpdateContentDocument = `
    mutation CampaignUpdateContent($id: CampaignId!, $content: EmailContentInput!) {
  updateCampaignContent(id: $id, content: $content) {
    id
  }
}
    `;
export const CampaignUpdateAudienceDocument = `
    mutation CampaignUpdateAudience($id: CampaignId!, $audience: AudienceInput!) {
  updateCampaignAudience(id: $id, audience: $audience) {
    ...CampaignEditFields
  }
}
    fragment CampaignAttachmentFields on Attachment {
  filename
  size
  url
}
fragment CampaignEditFields on Campaign {
  id
  title
  label
  subject
  fromName
  fromEmail
  replyTo
  status
  html
  plainText
  format
  templateJson
  queryString
  trackOpens
  trackClicks
  scheduledAt
  timezone
  ignoreLinkChecks
  previewUrl
  attachments {
    ...CampaignAttachmentFields
  }
  audience {
    lists(first: 100) {
      nodes {
        id
      }
    }
    excludedLists(first: 100) {
      nodes {
        id
      }
    }
    segments(first: 100) {
      nodes {
        id
      }
    }
    excludedSegments(first: 100) {
      nodes {
        id
      }
    }
  }
}`;
export const CampaignScheduleDocument = `
    mutation CampaignSchedule($id: CampaignId!, $input: ScheduleCampaignInput!) {
  scheduleCampaign(id: $id, input: $input) {
    id
    status
    scheduledAt
    timezone
  }
}
    `;
export const CampaignUnscheduleDocument = `
    mutation CampaignUnschedule($id: CampaignId!) {
  unscheduleCampaign(id: $id) {
    id
    status
    scheduledAt
  }
}
    `;
export const CampaignSendNowDocument = `
    mutation CampaignSendNow($id: CampaignId!, $audience: AudienceInput!) {
  sendCampaignNow(id: $id, audience: $audience) {
    id
    status
  }
}
    `;
export const CampaignDismissLinkChecksDocument = `
    mutation CampaignDismissLinkChecks($id: CampaignId!) {
  dismissLinkChecks(id: $id) {
    id
    ignoreLinkChecks
  }
}
    `;
export const CampaignUploadAttachmentDocument = `
    mutation CampaignUploadAttachment($id: CampaignId!, $file: Upload!) {
  uploadCampaignAttachment(id: $id, file: $file) {
    ...CampaignAttachmentFields
  }
}
    fragment CampaignAttachmentFields on Attachment {
  filename
  size
  url
}`;
export const CampaignDeleteAttachmentDocument = `
    mutation CampaignDeleteAttachment($id: CampaignId!, $filename: String!) {
  deleteCampaignAttachment(id: $id, filename: $filename) {
    ...CampaignAttachmentFields
  }
}
    fragment CampaignAttachmentFields on Attachment {
  filename
  size
  url
}`;
export const CampaignFetchHtmlDocument = `
    mutation CampaignFetchHtml($brandId: BrandId!, $url: String!) {
  fetchHtmlFromUrl(brandId: $brandId, url: $url)
}
    `;
export const CampaignReadHtmlUploadDocument = `
    mutation CampaignReadHtmlUpload($file: Upload!) {
  readHtmlUpload(file: $file)
}
    `;
export const CampaignProgressDocument = `
    subscription CampaignProgress($id: CampaignId!) {
  campaignProgress(id: $id) {
    campaignId
    status
    recipients
    toSend
    errors
    progress
  }
}
    `;
export const CampaignReportDocument = `
    query CampaignReport($id: CampaignId!, $bucket: TimelineBucket) {
  campaign(id: $id) {
    id
    title
    subject
    label
    status
    fromName
    fromEmail
    recipients
    toSend
    sentAt
    scheduledAt
    timezone
    previewUrl
    webVersionUrl
    brand {
      id
      name
    }
    report {
      title
      subject
      sentAt
      fromName
      fromEmail
      lists {
        id
        name
      }
      segments {
        id
        name
      }
      recipients
      toSend
      sent
      delivered
      deliveryTracked
      opensTracked
      unopened
      uniqueOpens
      totalOpens
      uniqueClicks
      totalClicks
      machineOpens
      machineClicks
      unsubscribed
      bounced
      bouncedHard
      bouncedSoft
      complained
      rejected
      deliveryRate
      bounceRate
      complaintRate
      unsubscribeRate
      openRate
      clickRate
      clickToOpenRate
      score
      scoreBreakdown {
        label
        impact
        value
      }
      devices {
        kind
        count
      }
      clients {
        name
        count
      }
      topCountries(first: 10) {
        country
        count
      }
      topRegions(first: 10) {
        name
        count
      }
      topCities(first: 10) {
        name
        count
      }
      geoAttribution
      timeline(bucket: $bucket) {
        at
        opens
        clicks
      }
    }
  }
}
    `;
export const ReportOpenedDocument = `
    query ReportOpened($id: CampaignId!, $first: Int, $after: String, $last: Int, $before: String, $includeMachine: Boolean!) {
  campaign(id: $id) {
    id
    report {
      opened(
        first: $first
        after: $after
        last: $last
        before: $before
        includeMachine: $includeMachine
      ) {
        ...ReportEngagementPage
      }
    }
  }
}
    fragment ReportPageInfo on PageInfo {
  hasNextPage
  hasPreviousPage
  startCursor
  endCursor
}
fragment ReportEngagementPage on RecipientEngagementConnection {
  totalCount
  pageInfo {
    ...ReportPageInfo
  }
  nodes {
    subscriberId
    email
    name
    firstAt
    lastAt
    count
  }
}`;
export const ReportClickedDocument = `
    query ReportClicked($id: CampaignId!, $first: Int, $after: String, $last: Int, $before: String, $linkId: LinkId, $includeMachine: Boolean!) {
  campaign(id: $id) {
    id
    report {
      clicked(
        first: $first
        after: $after
        last: $last
        before: $before
        linkId: $linkId
        includeMachine: $includeMachine
      ) {
        ...ReportEngagementPage
      }
    }
  }
}
    fragment ReportPageInfo on PageInfo {
  hasNextPage
  hasPreviousPage
  startCursor
  endCursor
}
fragment ReportEngagementPage on RecipientEngagementConnection {
  totalCount
  pageInfo {
    ...ReportPageInfo
  }
  nodes {
    subscriberId
    email
    name
    firstAt
    lastAt
    count
  }
}`;
export const ReportDeliveryDocument = `
    query ReportDelivery($id: CampaignId!, $first: Int, $after: String, $last: Int, $before: String, $delivered: Boolean!, $bounced: Boolean!, $complained: Boolean!) {
  campaign(id: $id) {
    id
    report {
      deliveredRecipients(first: $first, after: $after, last: $last, before: $before) @include(if: $delivered) {
        ...ReportDeliveryPage
      }
      bouncedRecipients(first: $first, after: $after, last: $last, before: $before) @include(if: $bounced) {
        ...ReportDeliveryPage
      }
      complainedRecipients(first: $first, after: $after, last: $last, before: $before) @include(if: $complained) {
        ...ReportDeliveryPage
      }
    }
  }
}
    fragment ReportPageInfo on PageInfo {
  hasNextPage
  hasPreviousPage
  startCursor
  endCursor
}
fragment ReportDeliveryPage on DeliveryRecipientConnection {
  totalCount
  pageInfo {
    ...ReportPageInfo
  }
  nodes {
    subscriberId
    email
    name
    at
    detail
    bounceType
  }
}`;
export const ReportUnsubscribedDocument = `
    query ReportUnsubscribed($id: CampaignId!, $first: Int, $after: String, $last: Int, $before: String) {
  campaign(id: $id) {
    id
    report {
      unsubscribedSubscribers(
        first: $first
        after: $after
        last: $last
        before: $before
      ) {
        totalCount
        pageInfo {
          ...ReportPageInfo
        }
        nodes {
          subscriberId
          email
          name
          at
        }
      }
    }
  }
}
    fragment ReportPageInfo on PageInfo {
  hasNextPage
  hasPreviousPage
  startCursor
  endCursor
}`;
export const ReportLinksDocument = `
    query ReportLinks($id: CampaignId!, $first: Int, $after: String, $last: Int, $before: String) {
  campaign(id: $id) {
    id
    report {
      links(first: $first, after: $after, last: $last, before: $before) {
        totalCount
        pageInfo {
          ...ReportPageInfo
        }
        nodes {
          id
          url
          uniqueClicks
          totalClicks
        }
      }
    }
  }
}
    fragment ReportPageInfo on PageInfo {
  hasNextPage
  hasPreviousPage
  startCursor
  endCursor
}`;
export const CampaignStatusPollDocument = `
    query CampaignStatusPoll($id: CampaignId!) {
  campaign(id: $id) {
    id
    status
    recipients
    toSend
  }
}
    `;
export const CampaignStopDocument = `
    mutation CampaignStop($id: CampaignId!) {
  stopCampaign(id: $id) {
    id
    status
  }
}
    `;
export const CampaignSaveAsTemplateDocument = `
    mutation CampaignSaveAsTemplate($id: CampaignId!, $name: String!) {
  saveCampaignAsTemplate(id: $id, name: $name) {
    id
    name
  }
}
    `;
export const MeDocument = `
    query Me {
  me {
    id
    name
    email
    company
    timezone
    kind
    brandScope
    twoFactorEnabled
    scopes
  }
}
    `;
export const ShellBrandsDocument = `
    query ShellBrands {
  brands(first: 100) {
    nodes {
      id
      name
      fromEmail
      logoUrl
    }
  }
}
    `;
export const SearchDocument = `
    query Search($query: String!, $first: Int) {
  search(query: $query, first: $first) {
    kind
    id
    title
    subtitle
    brandId
    listId
  }
}
    `;
export const LogoutDocument = `
    mutation Logout {
  logout
}
    `;
export const DashboardOverviewDocument = `
    query DashboardOverview($id: BrandId!, $days: Int) {
  brand(id: $id) {
    id
    name
    stats {
      listCount
      subscriberCount
      campaignCount
      sentLast30Days
    }
    dashboard(days: $days) {
      totalSubscribers
      subscriberDelta
      campaignsSent
      recipients
      avgOpenRate
      avgClickRate
      series {
        date
        sent
        opens
        clicks
        subscribed
        unsubscribed
      }
    }
    campaigns(first: 5) {
      nodes {
        id
        title
        subject
        status
        sentAt
        scheduledAt
        createdAt
        stats {
          recipients
          opensTracked
          openRate
          clickRate
        }
      }
    }
    lists(first: 5, includeHidden: false) {
      totalCount
      nodes {
        id
        name
        counts {
          active
          total
        }
      }
    }
  }
}
    `;
export const DeliverabilitySuppressionsDocument = `
    query DeliverabilitySuppressions($brandId: BrandId!, $first: Int, $after: String, $last: Int, $before: String, $search: String) {
  brand(id: $brandId) {
    id
    suppressions(
      first: $first
      after: $after
      last: $last
      before: $before
      search: $search
    ) {
      totalCount
      pageInfo {
        hasNextPage
        hasPreviousPage
        startCursor
        endCursor
      }
      nodes {
        id
        email
        createdAt
        blockAttempts
      }
    }
  }
}
    `;
export const DeliverabilityBlockedDomainsDocument = `
    query DeliverabilityBlockedDomains($brandId: BrandId!, $first: Int, $after: String, $last: Int, $before: String, $search: String) {
  brand(id: $brandId) {
    id
    blockedDomains(
      first: $first
      after: $after
      last: $last
      before: $before
      search: $search
    ) {
      totalCount
      pageInfo {
        hasNextPage
        hasPreviousPage
        startCursor
        endCursor
      }
      nodes {
        id
        domain
        createdAt
        blockAttempts
      }
    }
  }
}
    `;
export const DeliverabilityAddSuppressionsDocument = `
    mutation DeliverabilityAddSuppressions($brandId: BrandId!, $emails: [String!]!) {
  addSuppressions(brandId: $brandId, emails: $emails) {
    affected
  }
}
    `;
export const DeliverabilityImportSuppressionsDocument = `
    mutation DeliverabilityImportSuppressions($brandId: BrandId!, $file: Upload!) {
  importSuppressions(brandId: $brandId, file: $file) {
    affected
  }
}
    `;
export const DeliverabilityDeleteSuppressionDocument = `
    mutation DeliverabilityDeleteSuppression($id: SuppressionId!) {
  deleteSuppression(id: $id)
}
    `;
export const DeliverabilityClearSuppressionsDocument = `
    mutation DeliverabilityClearSuppressions($brandId: BrandId!) {
  clearSuppressions(brandId: $brandId) {
    affected
  }
}
    `;
export const DeliverabilityAddBlockedDomainsDocument = `
    mutation DeliverabilityAddBlockedDomains($brandId: BrandId!, $domains: [String!]!) {
  addBlockedDomains(brandId: $brandId, domains: $domains) {
    affected
  }
}
    `;
export const DeliverabilityImportBlockedDomainsDocument = `
    mutation DeliverabilityImportBlockedDomains($brandId: BrandId!, $file: Upload!) {
  importBlockedDomains(brandId: $brandId, file: $file) {
    affected
  }
}
    `;
export const DeliverabilityDeleteBlockedDomainDocument = `
    mutation DeliverabilityDeleteBlockedDomain($id: BlockedDomainId!) {
  deleteBlockedDomain(id: $id)
}
    `;
export const DeliverabilityClearBlockedDomainsDocument = `
    mutation DeliverabilityClearBlockedDomains($brandId: BrandId!) {
  clearBlockedDomains(brandId: $brandId) {
    affected
  }
}
    `;
export const CompileMjmlDocument = `
    query CompileMjml($mjml: String!) {
  compileMjml(mjml: $mjml)
}
    `;
export const SendTestEmailDocument = `
    mutation SendTestEmail($input: SendTestEmailInput!) {
  sendTestEmail(input: $input)
}
    `;
export const BrandMediaDocument = `
    query BrandMedia($brandId: BrandId!, $first: Int, $after: String, $search: String) {
  brand(id: $brandId) {
    id
    media(first: $first, after: $after, search: $search) {
      nodes {
        ...MediaAssetFields
      }
      pageInfo {
        hasNextPage
        endCursor
      }
    }
  }
}
    fragment MediaAssetFields on MediaAsset {
  id
  url
  thumbnailUrl
  filename
  mimeType
  size
  width
  height
  alt
}`;
export const UploadMediaAssetDocument = `
    mutation UploadMediaAsset($brandId: BrandId!, $file: Upload!, $alt: String) {
  uploadMediaAsset(brandId: $brandId, file: $file, alt: $alt) {
    ...MediaAssetFields
  }
}
    fragment MediaAssetFields on MediaAsset {
  id
  url
  thumbnailUrl
  filename
  mimeType
  size
  width
  height
  alt
}`;
export const DeleteMediaAssetsDocument = `
    mutation DeleteMediaAssets($ids: [MediaAssetId!]!) {
  deleteMediaAssets(ids: $ids)
}
    `;
export const PlainTextFromHtmlDocument = `
    query PlainTextFromHtml($html: String!) {
  plainTextFromHtml(html: $html)
}
    `;
export const BrandPersonalizationDocument = `
    query BrandPersonalization($brandId: BrandId!) {
  brand(id: $brandId) {
    id
    personalization {
      ...PersonalizationFields
    }
  }
}
    fragment PersonalizationFields on Personalization {
  syntax
  mergeTags {
    label
    value
    group
    sample
    description
  }
  logicTags {
    label
    open
    close
    group
    description
  }
  displayConditions {
    label
    before
    after
    group
    description
  }
}`;
export const ListPersonalizationDocument = `
    query ListPersonalization($listId: ListId!) {
  list(id: $listId) {
    id
    personalization {
      ...PersonalizationFields
    }
  }
}
    fragment PersonalizationFields on Personalization {
  syntax
  mergeTags {
    label
    value
    group
    sample
    description
  }
  logicTags {
    label
    open
    close
    group
    description
  }
  displayConditions {
    label
    before
    after
    group
    description
  }
}`;
export const RenderPreviewDocument = `
    query RenderPreview($input: RenderPreviewInput!) {
  renderPreview(input: $input) {
    content
    subject
    subscriberFound
  }
}
    `;
export const PreviewSubscriberSearchDocument = `
    query PreviewSubscriberSearch($listId: ListId!, $search: String, $first: Int) {
  list(id: $listId) {
    id
    subscribers(first: $first, search: $search, status: ACTIVE) {
      nodes {
        id
        email
        name
      }
    }
  }
}
    `;
export const CampaignVersionsDocument = `
    query CampaignVersions($id: CampaignId!, $first: Int) {
  campaign(id: $id) {
    id
    versions(first: $first) {
      nodes {
        ...ContentVersionSummary
      }
    }
  }
}
    fragment ContentVersionSummary on ContentVersion {
  id
  createdAt
  isAutomatic
  label
  author {
    id
    name
  }
}`;
export const TemplateVersionsDocument = `
    query TemplateVersions($id: TemplateId!, $first: Int) {
  template(id: $id) {
    id
    versions(first: $first) {
      nodes {
        ...ContentVersionSummary
      }
    }
  }
}
    fragment ContentVersionSummary on ContentVersion {
  id
  createdAt
  isAutomatic
  label
  author {
    id
    name
  }
}`;
export const AresEmailVersionsDocument = `
    query AresEmailVersions($id: AresEmailId!, $first: Int) {
  autoresponderEmail(id: $id) {
    id
    versions(first: $first) {
      nodes {
        ...ContentVersionSummary
      }
    }
  }
}
    fragment ContentVersionSummary on ContentVersion {
  id
  createdAt
  isAutomatic
  label
  author {
    id
    name
  }
}`;
export const ContentVersionDocument = `
    query ContentVersion($id: ContentVersionId!) {
  contentVersion(id: $id) {
    id
    content
    html
  }
}
    `;
export const CreateContentVersionDocument = `
    mutation CreateContentVersion($input: CreateContentVersionInput!) {
  createContentVersion(input: $input) {
    ...ContentVersionSummary
  }
}
    fragment ContentVersionSummary on ContentVersion {
  id
  createdAt
  isAutomatic
  label
  author {
    id
    name
  }
}`;
export const RestoreContentVersionDocument = `
    mutation RestoreContentVersion($id: ContentVersionId!) {
  restoreContentVersion(id: $id) {
    id
    createdAt
    content
    html
    plainText
    format
  }
}
    `;
export const FormsIndexDocument = `
    query FormsIndex($brandId: BrandId!, $first: Int, $after: String, $last: Int, $before: String) {
  brand(id: $brandId) {
    id
    forms(first: $first, after: $after, last: $last, before: $before) {
      totalCount
      pageInfo {
        hasNextPage
        hasPreviousPage
        startCursor
        endCursor
      }
      nodes {
        ...FormDetailFields
      }
    }
  }
}
    fragment FormFieldDefFields on FormField {
  name
  label
  kind
  required
  hint
  placeholder
  syncToList
  options {
    value
    label
  }
}
fragment FormSummaryFields on Form {
  id
  name
  subscribeMode
  submissionCount
  createdAt
  updatedAt
  list {
    id
    name
  }
}
fragment FormDetailFields on Form {
  ...FormSummaryFields
  fields {
    ...FormFieldDefFields
  }
}`;
export const FormDetailDocument = `
    query FormDetail($id: FormId!) {
  form(id: $id) {
    ...FormDetailFields
  }
}
    fragment FormFieldDefFields on FormField {
  name
  label
  kind
  required
  hint
  placeholder
  syncToList
  options {
    value
    label
  }
}
fragment FormSummaryFields on Form {
  id
  name
  subscribeMode
  submissionCount
  createdAt
  updatedAt
  list {
    id
    name
  }
}
fragment FormDetailFields on Form {
  ...FormSummaryFields
  fields {
    ...FormFieldDefFields
  }
}`;
export const FormSubmissionsDocument = `
    query FormSubmissions($id: FormId!, $first: Int, $after: String, $last: Int, $before: String, $search: String) {
  form(id: $id) {
    id
    submissions(
      first: $first
      after: $after
      last: $last
      before: $before
      search: $search
    ) {
      totalCount
      pageInfo {
        hasNextPage
        hasPreviousPage
        startCursor
        endCursor
      }
      nodes {
        ...FormSubmissionFields
      }
    }
  }
}
    fragment FormSubmissionFields on FormSubmission {
  id
  email
  name
  locale
  fields
  message
  pageUrl
  referrer
  utm
  country
  outcome
  createdAt
  consent {
    processing
    marketing
    givenAt
    text
  }
  subscriber {
    id
    list {
      id
    }
  }
}`;
export const FormListOptionsDocument = `
    query FormListOptions($brandId: BrandId!) {
  brand(id: $brandId) {
    id
    lists(first: 500, includeHidden: true) {
      nodes {
        id
        name
      }
    }
  }
}
    `;
export const FormOptionsDocument = `
    query FormOptions($brandId: BrandId!) {
  brand(id: $brandId) {
    id
    forms(first: 500) {
      nodes {
        id
        name
      }
    }
  }
}
    `;
export const FormsCreateDocument = `
    mutation FormsCreate($brandId: BrandId!, $input: FormInput!) {
  createForm(brandId: $brandId, input: $input) {
    ...FormDetailFields
  }
}
    fragment FormFieldDefFields on FormField {
  name
  label
  kind
  required
  hint
  placeholder
  syncToList
  options {
    value
    label
  }
}
fragment FormSummaryFields on Form {
  id
  name
  subscribeMode
  submissionCount
  createdAt
  updatedAt
  list {
    id
    name
  }
}
fragment FormDetailFields on Form {
  ...FormSummaryFields
  fields {
    ...FormFieldDefFields
  }
}`;
export const FormsUpdateDocument = `
    mutation FormsUpdate($id: FormId!, $input: FormInput!) {
  updateForm(id: $id, input: $input) {
    ...FormDetailFields
  }
}
    fragment FormFieldDefFields on FormField {
  name
  label
  kind
  required
  hint
  placeholder
  syncToList
  options {
    value
    label
  }
}
fragment FormSummaryFields on Form {
  id
  name
  subscribeMode
  submissionCount
  createdAt
  updatedAt
  list {
    id
    name
  }
}
fragment FormDetailFields on Form {
  ...FormSummaryFields
  fields {
    ...FormFieldDefFields
  }
}`;
export const FormsDeleteDocument = `
    mutation FormsDelete($id: FormId!) {
  deleteForm(id: $id)
}
    `;
export const ImportsLatestDocument = `
    query ImportsLatest($listId: ListId!) {
  list(id: $listId) {
    id
    latestImport {
      ...ImportJobFields
    }
  }
}
    fragment ImportJobFields on ImportJob {
  id
  mode
  status
  filename
  totalRows
  processedRows
  affected
  skipped
  error
  skippedRowsUrl
  startedAt
  finishedAt
}`;
export const ImportsJobDocument = `
    query ImportsJob($id: ImportJobId!) {
  importJob(id: $id) {
    ...ImportJobFields
  }
}
    fragment ImportJobFields on ImportJob {
  id
  mode
  status
  filename
  totalRows
  processedRows
  affected
  skipped
  error
  skippedRowsUrl
  startedAt
  finishedAt
}`;
export const ImportsStartDocument = `
    mutation ImportsStart($input: StartImportInput!) {
  startSubscriberImport(input: $input) {
    ...ImportJobFields
  }
}
    fragment ImportJobFields on ImportJob {
  id
  mode
  status
  filename
  totalRows
  processedRows
  affected
  skipped
  error
  skippedRowsUrl
  startedAt
  finishedAt
}`;
export const ImportsCancelDocument = `
    mutation ImportsCancel($id: ImportJobId!) {
  cancelImport(id: $id) {
    ...ImportJobFields
  }
}
    fragment ImportJobFields on ImportJob {
  id
  mode
  status
  filename
  totalRows
  processedRows
  affected
  skipped
  error
  skippedRowsUrl
  startedAt
  finishedAt
}`;
export const ListsIndexDocument = `
    query ListsIndex($brandId: BrandId!, $first: Int, $after: String, $last: Int, $before: String, $search: String) {
  brand(id: $brandId) {
    id
    name
    lists(
      first: $first
      after: $after
      last: $last
      before: $before
      search: $search
      includeHidden: true
    ) {
      totalCount
      pageInfo {
        hasNextPage
        hasPreviousPage
        startCursor
        endCursor
      }
      nodes {
        id
        name
        hidden
        doubleOptIn
        counts {
          ...ListCountsFields
        }
      }
    }
  }
}
    fragment ListCountsFields on ListCounts {
  active
  unconfirmed
  unsubscribed
  bounced
  softBounced
  complained
  total
}`;
export const ListDetailDocument = `
    query ListDetail($id: ListId!) {
  list(id: $id) {
    id
    name
    hidden
    doubleOptIn
    brand {
      id
      name
    }
    counts {
      ...ListCountsFields
    }
    customFields {
      name
      type
    }
  }
}
    fragment ListCountsFields on ListCounts {
  active
  unconfirmed
  unsubscribed
  bounced
  softBounced
  complained
  total
}`;
export const ListSettingsDocument = `
    query ListSettings($id: ListId!) {
  list(id: $id) {
    id
    name
    doubleOptIn
    subscribedUrl
    confirmUrl
    alreadySubscribedUrl
    unsubscribedUrl
    noConsentUrl
    reconsentSuccessUrl
    confirmationEmail {
      enabled
      subject
      body
      missingConfirmationLink
    }
    thankYouEmail {
      enabled
      subject
      body
    }
    goodbyeEmail {
      enabled
      subject
      body
    }
    unsubscribeFromAllLists
    unsubscribeConfirm
    gdprEnabled
    marketingPermission
    whatToExpect
  }
}
    `;
export const ListEmbedDocument = `
    query ListEmbed($id: ListId!) {
  list(id: $id) {
    id
    embed {
      subscribeUrl
      htmlForm
      iframe
    }
  }
}
    `;
export const ListsCreateDocument = `
    mutation ListsCreate($brandId: BrandId!, $input: CreateListInput!) {
  createList(brandId: $brandId, input: $input) {
    id
    name
  }
}
    `;
export const ListsUpdateDocument = `
    mutation ListsUpdate($id: ListId!, $input: UpdateListInput!) {
  updateList(id: $id, input: $input) {
    id
    name
  }
}
    `;
export const ListsDeleteDocument = `
    mutation ListsDelete($id: ListId!) {
  deleteList(id: $id)
}
    `;
export const ListsSetHiddenDocument = `
    mutation ListsSetHidden($id: ListId!, $hidden: Boolean!) {
  setListHidden(id: $id, hidden: $hidden) {
    id
    hidden
  }
}
    `;
export const ListsAddCustomFieldDocument = `
    mutation ListsAddCustomField($listId: ListId!, $name: String!, $type: CustomFieldType!) {
  addCustomField(listId: $listId, name: $name, type: $type) {
    id
    customFields {
      name
      type
    }
  }
}
    `;
export const ListsDeleteCustomFieldDocument = `
    mutation ListsDeleteCustomField($listId: ListId!, $name: String!) {
  deleteCustomField(listId: $listId, name: $name) {
    id
    customFields {
      name
      type
    }
  }
}
    `;
export const ListsRunHousekeepingDocument = `
    mutation ListsRunHousekeeping($listId: ListId!, $action: HousekeepingAction!, $days: Int) {
  runHousekeeping(listId: $listId, action: $action, days: $days) {
    affected
  }
}
    `;
export const ListsConflictsDocument = `
    query ListsConflicts($brandId: BrandId!, $first: Int, $after: String, $last: Int, $before: String) {
  brand(id: $brandId) {
    id
    subscriberConflicts(first: $first, after: $after, last: $last, before: $before) {
      totalCount
      pageInfo {
        hasNextPage
        hasPreviousPage
        startCursor
        endCursor
      }
      nodes {
        email
        listCount
        listNames
      }
    }
  }
}
    `;
export const PublicListFormDocument = `
    query PublicListForm($listToken: ListId!) {
  publicListForm(listToken: $listToken) {
    listName
    brand {
      ...PublicBrandFields
    }
    doubleOptIn
    customFields {
      name
      type
    }
    gdprEnabled
    marketingPermission
    whatToExpect
    captchaProvider
    captchaSiteKey
  }
}
    fragment PublicBrandFields on PublicBrand {
  name
  logoUrl
}`;
export const PublicSubscribeDocument = `
    mutation PublicSubscribe($input: PublicSubscribeInput!) {
  subscribe(input: $input) {
    outcome
    redirectUrl
  }
}
    `;
export const PublicConfirmSubscriptionDocument = `
    mutation PublicConfirmSubscription($listToken: ListId!, $subscriberToken: SubscriberId!) {
  confirmSubscription(listToken: $listToken, subscriberToken: $subscriberToken) {
    ok
    listName
    brand {
      ...PublicBrandFields
    }
    redirectUrl
  }
}
    fragment PublicBrandFields on PublicBrand {
  name
  logoUrl
}`;
export const PublicUnsubscribePreviewDocument = `
    query PublicUnsubscribePreview($listToken: ListId!, $subscriberToken: SubscriberId!) {
  unsubscribePreview(listToken: $listToken, subscriberToken: $subscriberToken) {
    emailMasked
    listName
    brand {
      ...PublicBrandFields
    }
    alreadyUnsubscribed
    appliesToAllLists
  }
}
    fragment PublicBrandFields on PublicBrand {
  name
  logoUrl
}`;
export const PublicUnsubscribeDocument = `
    mutation PublicUnsubscribe($listToken: ListId!, $subscriberToken: SubscriberId!) {
  unsubscribe(listToken: $listToken, subscriberToken: $subscriberToken) {
    ok
    redirectUrl
  }
}
    `;
export const PublicPreferencesDocument = `
    query PublicPreferences($listToken: ListId!, $subscriberToken: SubscriberId!) {
  preferences(listToken: $listToken, subscriberToken: $subscriberToken) {
    ...PublicPreferencesFields
  }
}
    fragment PublicBrandFields on PublicBrand {
  name
  logoUrl
}
fragment PublicPreferencesFields on Preferences {
  emailMasked
  brand {
    ...PublicBrandFields
  }
  lists {
    listToken
    name
    subscribed
  }
}`;
export const PublicSavePreferencesDocument = `
    mutation PublicSavePreferences($listToken: ListId!, $subscriberToken: SubscriberId!, $subscribedLists: [ListId!]!) {
  savePreferences(
    listToken: $listToken
    subscriberToken: $subscriberToken
    subscribedLists: $subscribedLists
  ) {
    ...PublicPreferencesFields
  }
}
    fragment PublicBrandFields on PublicBrand {
  name
  logoUrl
}
fragment PublicPreferencesFields on Preferences {
  emailMasked
  brand {
    ...PublicBrandFields
  }
  lists {
    listToken
    name
    subscribed
  }
}`;
export const PublicRequestDataDeletionDocument = `
    mutation PublicRequestDataDeletion($listToken: ListId!, $email: String!) {
  requestDataDeletion(listToken: $listToken, email: $email)
}
    `;
export const PublicConfirmDataDeletionDocument = `
    mutation PublicConfirmDataDeletion($token: String!) {
  confirmDataDeletion(token: $token)
}
    `;
export const SegmentsForListDocument = `
    query SegmentsForList($listId: ListId!, $first: Int, $after: String) {
  list(id: $listId) {
    id
    segments(first: $first, after: $after) {
      totalCount
      pageInfo {
        hasNextPage
        endCursor
      }
      nodes {
        ...SegmentFields
      }
    }
  }
}
    fragment SegmentFields on Segment {
  id
  name
  subscriberCount
  updatedAt
  conditions(first: 200) {
    nodes {
      id
      groupIndex
      field
      comparison
      value
    }
  }
}`;
export const SegmentsDetailDocument = `
    query SegmentsDetail($id: SegmentId!) {
  segment(id: $id) {
    ...SegmentFields
    availableFields {
      key
      label
      kind
      custom
    }
  }
}
    fragment SegmentFields on Segment {
  id
  name
  subscriberCount
  updatedAt
  conditions(first: 200) {
    nodes {
      id
      groupIndex
      field
      comparison
      value
    }
  }
}`;
export const SegmentsCreateDocument = `
    mutation SegmentsCreate($input: CreateSegmentInput!) {
  createSegment(input: $input) {
    id
    name
  }
}
    `;
export const SegmentsUpdateDocument = `
    mutation SegmentsUpdate($id: SegmentId!, $input: UpdateSegmentInput!) {
  updateSegment(id: $id, input: $input) {
    ...SegmentFields
  }
}
    fragment SegmentFields on Segment {
  id
  name
  subscriberCount
  updatedAt
  conditions(first: 200) {
    nodes {
      id
      groupIndex
      field
      comparison
      value
    }
  }
}`;
export const SegmentsDeleteDocument = `
    mutation SegmentsDelete($id: SegmentId!) {
  deleteSegment(id: $id)
}
    `;
export const SubscribersPageDocument = `
    query SubscribersPage($listId: ListId!, $first: Int, $after: String, $last: Int, $before: String, $status: SubscriberStatusFilter, $search: String) {
  list(id: $listId) {
    id
    subscribers(
      first: $first
      after: $after
      last: $last
      before: $before
      status: $status
      search: $search
    ) {
      totalCount
      pageInfo {
        hasNextPage
        hasPreviousPage
        startCursor
        endCursor
      }
      nodes {
        ...SubscriberRowFields
      }
    }
  }
}
    fragment SubscriberRowFields on Subscriber {
  id
  email
  name
  status
  joinedAt
  country
  source
}`;
export const SubscribersDetailDocument = `
    query SubscribersDetail($id: SubscriberId!) {
  subscriber(id: $id) {
    ...SubscriberDetailFields
  }
}
    fragment SubscriberDetailFields on Subscriber {
  id
  email
  name
  status
  joinedAt
  updatedAt
  ip
  country
  referrer
  notes
  gdprConsent
  source
  softBounceCount
  customFields {
    name
    type
    value
  }
}`;
export const SubscribersAddDocument = `
    mutation SubscribersAdd($listId: ListId!, $input: AddSubscriberInput!) {
  addSubscriber(listId: $listId, input: $input) {
    ...SubscriberRowFields
  }
}
    fragment SubscriberRowFields on Subscriber {
  id
  email
  name
  status
  joinedAt
  country
  source
}`;
export const SubscribersUpdateDocument = `
    mutation SubscribersUpdate($id: SubscriberId!, $input: UpdateSubscriberInput!) {
  updateSubscriber(id: $id, input: $input) {
    ...SubscriberDetailFields
  }
}
    fragment SubscriberDetailFields on Subscriber {
  id
  email
  name
  status
  joinedAt
  updatedAt
  ip
  country
  referrer
  notes
  gdprConsent
  source
  softBounceCount
  customFields {
    name
    type
    value
  }
}`;
export const SubscribersUnsubscribeDocument = `
    mutation SubscribersUnsubscribe($id: SubscriberId!) {
  unsubscribeSubscriber(id: $id) {
    ...SubscriberDetailFields
  }
}
    fragment SubscriberDetailFields on Subscriber {
  id
  email
  name
  status
  joinedAt
  updatedAt
  ip
  country
  referrer
  notes
  gdprConsent
  source
  softBounceCount
  customFields {
    name
    type
    value
  }
}`;
export const SubscribersResubscribeDocument = `
    mutation SubscribersResubscribe($id: SubscriberId!) {
  resubscribeSubscriber(id: $id) {
    ...SubscriberDetailFields
  }
}
    fragment SubscriberDetailFields on Subscriber {
  id
  email
  name
  status
  joinedAt
  updatedAt
  ip
  country
  referrer
  notes
  gdprConsent
  source
  softBounceCount
  customFields {
    name
    type
    value
  }
}`;
export const SubscribersDeleteDocument = `
    mutation SubscribersDelete($id: SubscriberId!) {
  deleteSubscriber(id: $id)
}
    `;
export const SubscribersBulkDocument = `
    mutation SubscribersBulk($listId: ListId!, $ids: [SubscriberId!]!, $action: BulkSubscriberAction!) {
  bulkSubscribers(listId: $listId, ids: $ids, action: $action) {
    affected
  }
}
    `;
export const TemplatesGalleryDocument = `
    query TemplatesGallery($brandId: BrandId!, $first: Int, $after: String, $last: Int, $before: String, $search: String) {
  brand(id: $brandId) {
    id
    name
    templates(
      first: $first
      after: $after
      last: $last
      before: $before
      search: $search
    ) {
      nodes {
        ...TemplateCardFields
      }
      pageInfo {
        hasNextPage
        hasPreviousPage
        startCursor
        endCursor
      }
      totalCount
    }
  }
}
    fragment TemplateCardFields on Template {
  id
  name
  previewUrl
  updatedAt
}`;
export const TemplatesEditorDocument = `
    query TemplatesEditor($id: TemplateId!) {
  template(id: $id) {
    id
    name
    html
    plainText
    format
    templateJson
    fromName
    fromEmail
    replyTo
    brand {
      id
      name
      fromName
      fromEmail
    }
  }
}
    `;
export const TemplatesBrandDefaultsDocument = `
    query TemplatesBrandDefaults($brandId: BrandId!) {
  brand(id: $brandId) {
    id
    fromName
    fromEmail
    replyTo
  }
}
    `;
export const TemplatesCreateDocument = `
    mutation TemplatesCreate($brandId: BrandId!, $input: CreateTemplateInput!) {
  createTemplate(brandId: $brandId, input: $input) {
    id
  }
}
    `;
export const TemplatesRenameDocument = `
    mutation TemplatesRename($id: TemplateId!, $input: UpdateTemplateInput!) {
  updateTemplate(id: $id, input: $input) {
    id
    name
  }
}
    `;
export const TemplatesUpdateContentDocument = `
    mutation TemplatesUpdateContent($id: TemplateId!, $content: EmailContentInput!) {
  updateTemplateContent(id: $id, content: $content) {
    id
    updatedAt
  }
}
    `;
export const TemplatesDuplicateDocument = `
    mutation TemplatesDuplicate($id: TemplateId!) {
  duplicateTemplate(id: $id) {
    id
  }
}
    `;
export const TemplatesDeleteDocument = `
    mutation TemplatesDelete($id: TemplateId!) {
  deleteTemplate(id: $id)
}
    `;
export const TemplatesUseInCampaignDocument = `
    mutation TemplatesUseInCampaign($brandId: BrandId!, $input: CreateCampaignInput!) {
  createCampaign(brandId: $brandId, input: $input) {
    id
  }
}
    `;

export type SdkFunctionWrapper = <T>(action: (requestHeaders?:Record<string, string>) => Promise<T>, operationName: string, operationType?: string, variables?: any) => Promise<T>;


const defaultWrapper: SdkFunctionWrapper = (action, _operationName, _operationType, _variables) => action();

export function getSdk(client: GraphQLClient, withWrapper: SdkFunctionWrapper = defaultWrapper) {
  return {
    AccessApiKeys(variables?: AccessApiKeysQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<AccessApiKeysQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<AccessApiKeysQuery>({ document: AccessApiKeysDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'AccessApiKeys', 'query', variables);
    },
    AccessCreateApiKey(variables: AccessCreateApiKeyMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<AccessCreateApiKeyMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<AccessCreateApiKeyMutation>({ document: AccessCreateApiKeyDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'AccessCreateApiKey', 'mutation', variables);
    },
    AccessUpdateApiKey(variables: AccessUpdateApiKeyMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<AccessUpdateApiKeyMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<AccessUpdateApiKeyMutation>({ document: AccessUpdateApiKeyDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'AccessUpdateApiKey', 'mutation', variables);
    },
    AccessRevokeApiKey(variables: AccessRevokeApiKeyMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<AccessRevokeApiKeyMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<AccessRevokeApiKeyMutation>({ document: AccessRevokeApiKeyDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'AccessRevokeApiKey', 'mutation', variables);
    },
    AccessTeamMembers(variables?: AccessTeamMembersQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<AccessTeamMembersQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<AccessTeamMembersQuery>({ document: AccessTeamMembersDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'AccessTeamMembers', 'query', variables);
    },
    AccessCreateTeamMember(variables: AccessCreateTeamMemberMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<AccessCreateTeamMemberMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<AccessCreateTeamMemberMutation>({ document: AccessCreateTeamMemberDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'AccessCreateTeamMember', 'mutation', variables);
    },
    AccessUpdateTeamMember(variables: AccessUpdateTeamMemberMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<AccessUpdateTeamMemberMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<AccessUpdateTeamMemberMutation>({ document: AccessUpdateTeamMemberDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'AccessUpdateTeamMember', 'mutation', variables);
    },
    AccessDeleteTeamMember(variables: AccessDeleteTeamMemberMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<AccessDeleteTeamMemberMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<AccessDeleteTeamMemberMutation>({ document: AccessDeleteTeamMemberDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'AccessDeleteTeamMember', 'mutation', variables);
    },
    AccountMe(variables?: AccountMeQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<AccountMeQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<AccountMeQuery>({ document: AccountMeDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'AccountMe', 'query', variables);
    },
    AccountUpdateProfile(variables: AccountUpdateProfileMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<AccountUpdateProfileMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<AccountUpdateProfileMutation>({ document: AccountUpdateProfileDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'AccountUpdateProfile', 'mutation', variables);
    },
    AccountChangePassword(variables: AccountChangePasswordMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<AccountChangePasswordMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<AccountChangePasswordMutation>({ document: AccountChangePasswordDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'AccountChangePassword', 'mutation', variables);
    },
    AccountBeginTotpEnrollment(variables?: AccountBeginTotpEnrollmentMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<AccountBeginTotpEnrollmentMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<AccountBeginTotpEnrollmentMutation>({ document: AccountBeginTotpEnrollmentDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'AccountBeginTotpEnrollment', 'mutation', variables);
    },
    AccountConfirmTotp(variables: AccountConfirmTotpMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<AccountConfirmTotpMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<AccountConfirmTotpMutation>({ document: AccountConfirmTotpDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'AccountConfirmTotp', 'mutation', variables);
    },
    AccountDisableTotp(variables: AccountDisableTotpMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<AccountDisableTotpMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<AccountDisableTotpMutation>({ document: AccountDisableTotpDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'AccountDisableTotp', 'mutation', variables);
    },
    AccountSessions(variables?: AccountSessionsQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<AccountSessionsQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<AccountSessionsQuery>({ document: AccountSessionsDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'AccountSessions', 'query', variables);
    },
    AccountRevokeSession(variables: AccountRevokeSessionMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<AccountRevokeSessionMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<AccountRevokeSessionMutation>({ document: AccountRevokeSessionDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'AccountRevokeSession', 'mutation', variables);
    },
    AccountRevokeOtherSessions(variables?: AccountRevokeOtherSessionsMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<AccountRevokeOtherSessionsMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<AccountRevokeOtherSessionsMutation>({ document: AccountRevokeOtherSessionsDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'AccountRevokeOtherSessions', 'mutation', variables);
    },
    AccountUpdateSesCredentials(variables: AccountUpdateSesCredentialsMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<AccountUpdateSesCredentialsMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<AccountUpdateSesCredentialsMutation>({ document: AccountUpdateSesCredentialsDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'AccountUpdateSesCredentials', 'mutation', variables);
    },
    AccountResetSchedulerLock(variables?: AccountResetSchedulerLockMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<AccountResetSchedulerLockMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<AccountResetSchedulerLockMutation>({ document: AccountResetSchedulerLockDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'AccountResetSchedulerLock', 'mutation', variables);
    },
    Login(variables: LoginMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<LoginMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<LoginMutation>({ document: LoginDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'Login', 'mutation', variables);
    },
    VerifyTwoFactor(variables: VerifyTwoFactorMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<VerifyTwoFactorMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<VerifyTwoFactorMutation>({ document: VerifyTwoFactorDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'VerifyTwoFactor', 'mutation', variables);
    },
    RequestPasswordReset(variables: RequestPasswordResetMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<RequestPasswordResetMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<RequestPasswordResetMutation>({ document: RequestPasswordResetDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'RequestPasswordReset', 'mutation', variables);
    },
    ResetPassword(variables: ResetPasswordMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<ResetPasswordMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<ResetPasswordMutation>({ document: ResetPasswordDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'ResetPassword', 'mutation', variables);
    },
    AutomationOverview(variables: AutomationOverviewQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<AutomationOverviewQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<AutomationOverviewQuery>({ document: AutomationOverviewDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'AutomationOverview', 'query', variables);
    },
    AutomationCreateRule(variables: AutomationCreateRuleMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<AutomationCreateRuleMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<AutomationCreateRuleMutation>({ document: AutomationCreateRuleDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'AutomationCreateRule', 'mutation', variables);
    },
    AutomationUpdateRule(variables: AutomationUpdateRuleMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<AutomationUpdateRuleMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<AutomationUpdateRuleMutation>({ document: AutomationUpdateRuleDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'AutomationUpdateRule', 'mutation', variables);
    },
    AutomationSetRuleEnabled(variables: AutomationSetRuleEnabledMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<AutomationSetRuleEnabledMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<AutomationSetRuleEnabledMutation>({ document: AutomationSetRuleEnabledDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'AutomationSetRuleEnabled', 'mutation', variables);
    },
    AutomationDeleteRule(variables: AutomationDeleteRuleMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<AutomationDeleteRuleMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<AutomationDeleteRuleMutation>({ document: AutomationDeleteRuleDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'AutomationDeleteRule', 'mutation', variables);
    },
    AutorespondersForList(variables: AutorespondersForListQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<AutorespondersForListQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<AutorespondersForListQuery>({ document: AutorespondersForListDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'AutorespondersForList', 'query', variables);
    },
    AutorespondersEmail(variables: AutorespondersEmailQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<AutorespondersEmailQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<AutorespondersEmailQuery>({ document: AutorespondersEmailDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'AutorespondersEmail', 'query', variables);
    },
    AutorespondersCreate(variables: AutorespondersCreateMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<AutorespondersCreateMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<AutorespondersCreateMutation>({ document: AutorespondersCreateDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'AutorespondersCreate', 'mutation', variables);
    },
    AutorespondersRename(variables: AutorespondersRenameMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<AutorespondersRenameMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<AutorespondersRenameMutation>({ document: AutorespondersRenameDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'AutorespondersRename', 'mutation', variables);
    },
    AutorespondersDelete(variables: AutorespondersDeleteMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<AutorespondersDeleteMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<AutorespondersDeleteMutation>({ document: AutorespondersDeleteDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'AutorespondersDelete', 'mutation', variables);
    },
    AutorespondersCreateEmail(variables: AutorespondersCreateEmailMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<AutorespondersCreateEmailMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<AutorespondersCreateEmailMutation>({ document: AutorespondersCreateEmailDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'AutorespondersCreateEmail', 'mutation', variables);
    },
    AutorespondersUpdateEmail(variables: AutorespondersUpdateEmailMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<AutorespondersUpdateEmailMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<AutorespondersUpdateEmailMutation>({ document: AutorespondersUpdateEmailDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'AutorespondersUpdateEmail', 'mutation', variables);
    },
    AutorespondersUpdateEmailContent(variables: AutorespondersUpdateEmailContentMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<AutorespondersUpdateEmailContentMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<AutorespondersUpdateEmailContentMutation>({ document: AutorespondersUpdateEmailContentDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'AutorespondersUpdateEmailContent', 'mutation', variables);
    },
    AutorespondersSetEmailEnabled(variables: AutorespondersSetEmailEnabledMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<AutorespondersSetEmailEnabledMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<AutorespondersSetEmailEnabledMutation>({ document: AutorespondersSetEmailEnabledDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'AutorespondersSetEmailEnabled', 'mutation', variables);
    },
    AutorespondersDuplicateEmail(variables: AutorespondersDuplicateEmailMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<AutorespondersDuplicateEmailMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<AutorespondersDuplicateEmailMutation>({ document: AutorespondersDuplicateEmailDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'AutorespondersDuplicateEmail', 'mutation', variables);
    },
    AutorespondersDeleteEmail(variables: AutorespondersDeleteEmailMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<AutorespondersDeleteEmailMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<AutorespondersDeleteEmailMutation>({ document: AutorespondersDeleteEmailDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'AutorespondersDeleteEmail', 'mutation', variables);
    },
    AutorespondersUploadAttachment(variables: AutorespondersUploadAttachmentMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<AutorespondersUploadAttachmentMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<AutorespondersUploadAttachmentMutation>({ document: AutorespondersUploadAttachmentDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'AutorespondersUploadAttachment', 'mutation', variables);
    },
    AutorespondersDeleteAttachment(variables: AutorespondersDeleteAttachmentMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<AutorespondersDeleteAttachmentMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<AutorespondersDeleteAttachmentMutation>({ document: AutorespondersDeleteAttachmentDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'AutorespondersDeleteAttachment', 'mutation', variables);
    },
    BrandsOverview(variables?: BrandsOverviewQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<BrandsOverviewQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<BrandsOverviewQuery>({ document: BrandsOverviewDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'BrandsOverview', 'query', variables);
    },
    BrandsCreate(variables: BrandsCreateMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<BrandsCreateMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<BrandsCreateMutation>({ document: BrandsCreateDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'BrandsCreate', 'mutation', variables);
    },
    BrandsDuplicate(variables: BrandsDuplicateMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<BrandsDuplicateMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<BrandsDuplicateMutation>({ document: BrandsDuplicateDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'BrandsDuplicate', 'mutation', variables);
    },
    BrandsDelete(variables: BrandsDeleteMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<BrandsDeleteMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<BrandsDeleteMutation>({ document: BrandsDeleteDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'BrandsDelete', 'mutation', variables);
    },
    BrandSettings(variables: BrandSettingsQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<BrandSettingsQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<BrandSettingsQuery>({ document: BrandSettingsDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'BrandSettings', 'query', variables);
    },
    BrandSettingsUpdate(variables: BrandSettingsUpdateMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<BrandSettingsUpdateMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<BrandSettingsUpdateMutation>({ document: BrandSettingsUpdateDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'BrandSettingsUpdate', 'mutation', variables);
    },
    BrandSettingsUploadLogo(variables: BrandSettingsUploadLogoMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<BrandSettingsUploadLogoMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<BrandSettingsUploadLogoMutation>({ document: BrandSettingsUploadLogoDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'BrandSettingsUploadLogo', 'mutation', variables);
    },
    BrandSettingsDeleteLogo(variables: BrandSettingsDeleteLogoMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<BrandSettingsDeleteLogoMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<BrandSettingsDeleteLogoMutation>({ document: BrandSettingsDeleteLogoDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'BrandSettingsDeleteLogo', 'mutation', variables);
    },
    BrandSettingsVerifySes(variables: BrandSettingsVerifySesMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<BrandSettingsVerifySesMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<BrandSettingsVerifySesMutation>({ document: BrandSettingsVerifySesDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'BrandSettingsVerifySes', 'mutation', variables);
    },
    BrandTeam(variables: BrandTeamQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<BrandTeamQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<BrandTeamQuery>({ document: BrandTeamDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'BrandTeam', 'query', variables);
    },
    BrandSetupSesEvents(variables: BrandSetupSesEventsMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<BrandSetupSesEventsMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<BrandSetupSesEventsMutation>({ document: BrandSetupSesEventsDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'BrandSetupSesEvents', 'mutation', variables);
    },
    CampaignList(variables: CampaignListQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<CampaignListQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<CampaignListQuery>({ document: CampaignListDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'CampaignList', 'query', variables);
    },
    CampaignNewDefaults(variables: CampaignNewDefaultsQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<CampaignNewDefaultsQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<CampaignNewDefaultsQuery>({ document: CampaignNewDefaultsDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'CampaignNewDefaults', 'query', variables);
    },
    CampaignCreate(variables: CampaignCreateMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<CampaignCreateMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<CampaignCreateMutation>({ document: CampaignCreateDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'CampaignCreate', 'mutation', variables);
    },
    CampaignDuplicate(variables: CampaignDuplicateMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<CampaignDuplicateMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<CampaignDuplicateMutation>({ document: CampaignDuplicateDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'CampaignDuplicate', 'mutation', variables);
    },
    CampaignDelete(variables: CampaignDeleteMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<CampaignDeleteMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<CampaignDeleteMutation>({ document: CampaignDeleteDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'CampaignDelete', 'mutation', variables);
    },
    CampaignEdit(variables: CampaignEditQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<CampaignEditQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<CampaignEditQuery>({ document: CampaignEditDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'CampaignEdit', 'query', variables);
    },
    CampaignAudienceOptions(variables: CampaignAudienceOptionsQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<CampaignAudienceOptionsQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<CampaignAudienceOptionsQuery>({ document: CampaignAudienceOptionsDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'CampaignAudienceOptions', 'query', variables);
    },
    CampaignAudienceSize(variables: CampaignAudienceSizeQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<CampaignAudienceSizeQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<CampaignAudienceSizeQuery>({ document: CampaignAudienceSizeDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'CampaignAudienceSize', 'query', variables);
    },
    CampaignLinkCheck(variables: CampaignLinkCheckQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<CampaignLinkCheckQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<CampaignLinkCheckQuery>({ document: CampaignLinkCheckDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'CampaignLinkCheck', 'query', variables);
    },
    CampaignUpdate(variables: CampaignUpdateMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<CampaignUpdateMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<CampaignUpdateMutation>({ document: CampaignUpdateDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'CampaignUpdate', 'mutation', variables);
    },
    CampaignUpdateContent(variables: CampaignUpdateContentMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<CampaignUpdateContentMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<CampaignUpdateContentMutation>({ document: CampaignUpdateContentDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'CampaignUpdateContent', 'mutation', variables);
    },
    CampaignUpdateAudience(variables: CampaignUpdateAudienceMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<CampaignUpdateAudienceMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<CampaignUpdateAudienceMutation>({ document: CampaignUpdateAudienceDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'CampaignUpdateAudience', 'mutation', variables);
    },
    CampaignSchedule(variables: CampaignScheduleMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<CampaignScheduleMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<CampaignScheduleMutation>({ document: CampaignScheduleDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'CampaignSchedule', 'mutation', variables);
    },
    CampaignUnschedule(variables: CampaignUnscheduleMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<CampaignUnscheduleMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<CampaignUnscheduleMutation>({ document: CampaignUnscheduleDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'CampaignUnschedule', 'mutation', variables);
    },
    CampaignSendNow(variables: CampaignSendNowMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<CampaignSendNowMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<CampaignSendNowMutation>({ document: CampaignSendNowDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'CampaignSendNow', 'mutation', variables);
    },
    CampaignDismissLinkChecks(variables: CampaignDismissLinkChecksMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<CampaignDismissLinkChecksMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<CampaignDismissLinkChecksMutation>({ document: CampaignDismissLinkChecksDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'CampaignDismissLinkChecks', 'mutation', variables);
    },
    CampaignUploadAttachment(variables: CampaignUploadAttachmentMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<CampaignUploadAttachmentMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<CampaignUploadAttachmentMutation>({ document: CampaignUploadAttachmentDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'CampaignUploadAttachment', 'mutation', variables);
    },
    CampaignDeleteAttachment(variables: CampaignDeleteAttachmentMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<CampaignDeleteAttachmentMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<CampaignDeleteAttachmentMutation>({ document: CampaignDeleteAttachmentDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'CampaignDeleteAttachment', 'mutation', variables);
    },
    CampaignFetchHtml(variables: CampaignFetchHtmlMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<CampaignFetchHtmlMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<CampaignFetchHtmlMutation>({ document: CampaignFetchHtmlDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'CampaignFetchHtml', 'mutation', variables);
    },
    CampaignReadHtmlUpload(variables: CampaignReadHtmlUploadMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<CampaignReadHtmlUploadMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<CampaignReadHtmlUploadMutation>({ document: CampaignReadHtmlUploadDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'CampaignReadHtmlUpload', 'mutation', variables);
    },
    CampaignProgress(variables: CampaignProgressSubscriptionVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<CampaignProgressSubscription> {
      return withWrapper((wrappedRequestHeaders) => client.request<CampaignProgressSubscription>({ document: CampaignProgressDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'CampaignProgress', 'subscription', variables);
    },
    CampaignReport(variables: CampaignReportQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<CampaignReportQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<CampaignReportQuery>({ document: CampaignReportDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'CampaignReport', 'query', variables);
    },
    ReportOpened(variables: ReportOpenedQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<ReportOpenedQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<ReportOpenedQuery>({ document: ReportOpenedDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'ReportOpened', 'query', variables);
    },
    ReportClicked(variables: ReportClickedQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<ReportClickedQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<ReportClickedQuery>({ document: ReportClickedDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'ReportClicked', 'query', variables);
    },
    ReportDelivery(variables: ReportDeliveryQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<ReportDeliveryQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<ReportDeliveryQuery>({ document: ReportDeliveryDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'ReportDelivery', 'query', variables);
    },
    ReportUnsubscribed(variables: ReportUnsubscribedQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<ReportUnsubscribedQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<ReportUnsubscribedQuery>({ document: ReportUnsubscribedDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'ReportUnsubscribed', 'query', variables);
    },
    ReportLinks(variables: ReportLinksQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<ReportLinksQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<ReportLinksQuery>({ document: ReportLinksDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'ReportLinks', 'query', variables);
    },
    CampaignStatusPoll(variables: CampaignStatusPollQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<CampaignStatusPollQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<CampaignStatusPollQuery>({ document: CampaignStatusPollDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'CampaignStatusPoll', 'query', variables);
    },
    CampaignStop(variables: CampaignStopMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<CampaignStopMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<CampaignStopMutation>({ document: CampaignStopDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'CampaignStop', 'mutation', variables);
    },
    CampaignSaveAsTemplate(variables: CampaignSaveAsTemplateMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<CampaignSaveAsTemplateMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<CampaignSaveAsTemplateMutation>({ document: CampaignSaveAsTemplateDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'CampaignSaveAsTemplate', 'mutation', variables);
    },
    Me(variables?: MeQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<MeQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<MeQuery>({ document: MeDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'Me', 'query', variables);
    },
    ShellBrands(variables?: ShellBrandsQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<ShellBrandsQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<ShellBrandsQuery>({ document: ShellBrandsDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'ShellBrands', 'query', variables);
    },
    Search(variables: SearchQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<SearchQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<SearchQuery>({ document: SearchDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'Search', 'query', variables);
    },
    Logout(variables?: LogoutMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<LogoutMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<LogoutMutation>({ document: LogoutDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'Logout', 'mutation', variables);
    },
    DashboardOverview(variables: DashboardOverviewQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<DashboardOverviewQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<DashboardOverviewQuery>({ document: DashboardOverviewDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'DashboardOverview', 'query', variables);
    },
    DeliverabilitySuppressions(variables: DeliverabilitySuppressionsQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<DeliverabilitySuppressionsQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<DeliverabilitySuppressionsQuery>({ document: DeliverabilitySuppressionsDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'DeliverabilitySuppressions', 'query', variables);
    },
    DeliverabilityBlockedDomains(variables: DeliverabilityBlockedDomainsQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<DeliverabilityBlockedDomainsQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<DeliverabilityBlockedDomainsQuery>({ document: DeliverabilityBlockedDomainsDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'DeliverabilityBlockedDomains', 'query', variables);
    },
    DeliverabilityAddSuppressions(variables: DeliverabilityAddSuppressionsMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<DeliverabilityAddSuppressionsMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<DeliverabilityAddSuppressionsMutation>({ document: DeliverabilityAddSuppressionsDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'DeliverabilityAddSuppressions', 'mutation', variables);
    },
    DeliverabilityImportSuppressions(variables: DeliverabilityImportSuppressionsMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<DeliverabilityImportSuppressionsMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<DeliverabilityImportSuppressionsMutation>({ document: DeliverabilityImportSuppressionsDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'DeliverabilityImportSuppressions', 'mutation', variables);
    },
    DeliverabilityDeleteSuppression(variables: DeliverabilityDeleteSuppressionMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<DeliverabilityDeleteSuppressionMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<DeliverabilityDeleteSuppressionMutation>({ document: DeliverabilityDeleteSuppressionDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'DeliverabilityDeleteSuppression', 'mutation', variables);
    },
    DeliverabilityClearSuppressions(variables: DeliverabilityClearSuppressionsMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<DeliverabilityClearSuppressionsMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<DeliverabilityClearSuppressionsMutation>({ document: DeliverabilityClearSuppressionsDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'DeliverabilityClearSuppressions', 'mutation', variables);
    },
    DeliverabilityAddBlockedDomains(variables: DeliverabilityAddBlockedDomainsMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<DeliverabilityAddBlockedDomainsMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<DeliverabilityAddBlockedDomainsMutation>({ document: DeliverabilityAddBlockedDomainsDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'DeliverabilityAddBlockedDomains', 'mutation', variables);
    },
    DeliverabilityImportBlockedDomains(variables: DeliverabilityImportBlockedDomainsMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<DeliverabilityImportBlockedDomainsMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<DeliverabilityImportBlockedDomainsMutation>({ document: DeliverabilityImportBlockedDomainsDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'DeliverabilityImportBlockedDomains', 'mutation', variables);
    },
    DeliverabilityDeleteBlockedDomain(variables: DeliverabilityDeleteBlockedDomainMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<DeliverabilityDeleteBlockedDomainMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<DeliverabilityDeleteBlockedDomainMutation>({ document: DeliverabilityDeleteBlockedDomainDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'DeliverabilityDeleteBlockedDomain', 'mutation', variables);
    },
    DeliverabilityClearBlockedDomains(variables: DeliverabilityClearBlockedDomainsMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<DeliverabilityClearBlockedDomainsMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<DeliverabilityClearBlockedDomainsMutation>({ document: DeliverabilityClearBlockedDomainsDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'DeliverabilityClearBlockedDomains', 'mutation', variables);
    },
    CompileMjml(variables: CompileMjmlQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<CompileMjmlQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<CompileMjmlQuery>({ document: CompileMjmlDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'CompileMjml', 'query', variables);
    },
    SendTestEmail(variables: SendTestEmailMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<SendTestEmailMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<SendTestEmailMutation>({ document: SendTestEmailDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'SendTestEmail', 'mutation', variables);
    },
    BrandMedia(variables: BrandMediaQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<BrandMediaQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<BrandMediaQuery>({ document: BrandMediaDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'BrandMedia', 'query', variables);
    },
    UploadMediaAsset(variables: UploadMediaAssetMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<UploadMediaAssetMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<UploadMediaAssetMutation>({ document: UploadMediaAssetDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'UploadMediaAsset', 'mutation', variables);
    },
    DeleteMediaAssets(variables: DeleteMediaAssetsMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<DeleteMediaAssetsMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<DeleteMediaAssetsMutation>({ document: DeleteMediaAssetsDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'DeleteMediaAssets', 'mutation', variables);
    },
    PlainTextFromHtml(variables: PlainTextFromHtmlQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<PlainTextFromHtmlQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<PlainTextFromHtmlQuery>({ document: PlainTextFromHtmlDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'PlainTextFromHtml', 'query', variables);
    },
    BrandPersonalization(variables: BrandPersonalizationQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<BrandPersonalizationQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<BrandPersonalizationQuery>({ document: BrandPersonalizationDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'BrandPersonalization', 'query', variables);
    },
    ListPersonalization(variables: ListPersonalizationQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<ListPersonalizationQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<ListPersonalizationQuery>({ document: ListPersonalizationDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'ListPersonalization', 'query', variables);
    },
    RenderPreview(variables: RenderPreviewQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<RenderPreviewQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<RenderPreviewQuery>({ document: RenderPreviewDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'RenderPreview', 'query', variables);
    },
    PreviewSubscriberSearch(variables: PreviewSubscriberSearchQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<PreviewSubscriberSearchQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<PreviewSubscriberSearchQuery>({ document: PreviewSubscriberSearchDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'PreviewSubscriberSearch', 'query', variables);
    },
    CampaignVersions(variables: CampaignVersionsQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<CampaignVersionsQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<CampaignVersionsQuery>({ document: CampaignVersionsDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'CampaignVersions', 'query', variables);
    },
    TemplateVersions(variables: TemplateVersionsQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<TemplateVersionsQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<TemplateVersionsQuery>({ document: TemplateVersionsDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'TemplateVersions', 'query', variables);
    },
    AresEmailVersions(variables: AresEmailVersionsQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<AresEmailVersionsQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<AresEmailVersionsQuery>({ document: AresEmailVersionsDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'AresEmailVersions', 'query', variables);
    },
    ContentVersion(variables: ContentVersionQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<ContentVersionQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<ContentVersionQuery>({ document: ContentVersionDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'ContentVersion', 'query', variables);
    },
    CreateContentVersion(variables: CreateContentVersionMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<CreateContentVersionMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<CreateContentVersionMutation>({ document: CreateContentVersionDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'CreateContentVersion', 'mutation', variables);
    },
    RestoreContentVersion(variables: RestoreContentVersionMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<RestoreContentVersionMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<RestoreContentVersionMutation>({ document: RestoreContentVersionDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'RestoreContentVersion', 'mutation', variables);
    },
    FormsIndex(variables: FormsIndexQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<FormsIndexQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<FormsIndexQuery>({ document: FormsIndexDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'FormsIndex', 'query', variables);
    },
    FormDetail(variables: FormDetailQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<FormDetailQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<FormDetailQuery>({ document: FormDetailDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'FormDetail', 'query', variables);
    },
    FormSubmissions(variables: FormSubmissionsQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<FormSubmissionsQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<FormSubmissionsQuery>({ document: FormSubmissionsDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'FormSubmissions', 'query', variables);
    },
    FormListOptions(variables: FormListOptionsQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<FormListOptionsQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<FormListOptionsQuery>({ document: FormListOptionsDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'FormListOptions', 'query', variables);
    },
    FormOptions(variables: FormOptionsQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<FormOptionsQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<FormOptionsQuery>({ document: FormOptionsDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'FormOptions', 'query', variables);
    },
    FormsCreate(variables: FormsCreateMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<FormsCreateMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<FormsCreateMutation>({ document: FormsCreateDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'FormsCreate', 'mutation', variables);
    },
    FormsUpdate(variables: FormsUpdateMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<FormsUpdateMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<FormsUpdateMutation>({ document: FormsUpdateDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'FormsUpdate', 'mutation', variables);
    },
    FormsDelete(variables: FormsDeleteMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<FormsDeleteMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<FormsDeleteMutation>({ document: FormsDeleteDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'FormsDelete', 'mutation', variables);
    },
    ImportsLatest(variables: ImportsLatestQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<ImportsLatestQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<ImportsLatestQuery>({ document: ImportsLatestDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'ImportsLatest', 'query', variables);
    },
    ImportsJob(variables: ImportsJobQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<ImportsJobQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<ImportsJobQuery>({ document: ImportsJobDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'ImportsJob', 'query', variables);
    },
    ImportsStart(variables: ImportsStartMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<ImportsStartMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<ImportsStartMutation>({ document: ImportsStartDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'ImportsStart', 'mutation', variables);
    },
    ImportsCancel(variables: ImportsCancelMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<ImportsCancelMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<ImportsCancelMutation>({ document: ImportsCancelDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'ImportsCancel', 'mutation', variables);
    },
    ListsIndex(variables: ListsIndexQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<ListsIndexQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<ListsIndexQuery>({ document: ListsIndexDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'ListsIndex', 'query', variables);
    },
    ListDetail(variables: ListDetailQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<ListDetailQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<ListDetailQuery>({ document: ListDetailDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'ListDetail', 'query', variables);
    },
    ListSettings(variables: ListSettingsQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<ListSettingsQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<ListSettingsQuery>({ document: ListSettingsDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'ListSettings', 'query', variables);
    },
    ListEmbed(variables: ListEmbedQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<ListEmbedQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<ListEmbedQuery>({ document: ListEmbedDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'ListEmbed', 'query', variables);
    },
    ListsCreate(variables: ListsCreateMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<ListsCreateMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<ListsCreateMutation>({ document: ListsCreateDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'ListsCreate', 'mutation', variables);
    },
    ListsUpdate(variables: ListsUpdateMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<ListsUpdateMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<ListsUpdateMutation>({ document: ListsUpdateDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'ListsUpdate', 'mutation', variables);
    },
    ListsDelete(variables: ListsDeleteMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<ListsDeleteMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<ListsDeleteMutation>({ document: ListsDeleteDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'ListsDelete', 'mutation', variables);
    },
    ListsSetHidden(variables: ListsSetHiddenMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<ListsSetHiddenMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<ListsSetHiddenMutation>({ document: ListsSetHiddenDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'ListsSetHidden', 'mutation', variables);
    },
    ListsAddCustomField(variables: ListsAddCustomFieldMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<ListsAddCustomFieldMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<ListsAddCustomFieldMutation>({ document: ListsAddCustomFieldDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'ListsAddCustomField', 'mutation', variables);
    },
    ListsDeleteCustomField(variables: ListsDeleteCustomFieldMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<ListsDeleteCustomFieldMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<ListsDeleteCustomFieldMutation>({ document: ListsDeleteCustomFieldDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'ListsDeleteCustomField', 'mutation', variables);
    },
    ListsRunHousekeeping(variables: ListsRunHousekeepingMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<ListsRunHousekeepingMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<ListsRunHousekeepingMutation>({ document: ListsRunHousekeepingDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'ListsRunHousekeeping', 'mutation', variables);
    },
    ListsConflicts(variables: ListsConflictsQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<ListsConflictsQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<ListsConflictsQuery>({ document: ListsConflictsDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'ListsConflicts', 'query', variables);
    },
    PublicListForm(variables: PublicListFormQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<PublicListFormQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<PublicListFormQuery>({ document: PublicListFormDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'PublicListForm', 'query', variables);
    },
    PublicSubscribe(variables: PublicSubscribeMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<PublicSubscribeMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<PublicSubscribeMutation>({ document: PublicSubscribeDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'PublicSubscribe', 'mutation', variables);
    },
    PublicConfirmSubscription(variables: PublicConfirmSubscriptionMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<PublicConfirmSubscriptionMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<PublicConfirmSubscriptionMutation>({ document: PublicConfirmSubscriptionDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'PublicConfirmSubscription', 'mutation', variables);
    },
    PublicUnsubscribePreview(variables: PublicUnsubscribePreviewQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<PublicUnsubscribePreviewQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<PublicUnsubscribePreviewQuery>({ document: PublicUnsubscribePreviewDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'PublicUnsubscribePreview', 'query', variables);
    },
    PublicUnsubscribe(variables: PublicUnsubscribeMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<PublicUnsubscribeMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<PublicUnsubscribeMutation>({ document: PublicUnsubscribeDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'PublicUnsubscribe', 'mutation', variables);
    },
    PublicPreferences(variables: PublicPreferencesQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<PublicPreferencesQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<PublicPreferencesQuery>({ document: PublicPreferencesDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'PublicPreferences', 'query', variables);
    },
    PublicSavePreferences(variables: PublicSavePreferencesMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<PublicSavePreferencesMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<PublicSavePreferencesMutation>({ document: PublicSavePreferencesDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'PublicSavePreferences', 'mutation', variables);
    },
    PublicRequestDataDeletion(variables: PublicRequestDataDeletionMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<PublicRequestDataDeletionMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<PublicRequestDataDeletionMutation>({ document: PublicRequestDataDeletionDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'PublicRequestDataDeletion', 'mutation', variables);
    },
    PublicConfirmDataDeletion(variables: PublicConfirmDataDeletionMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<PublicConfirmDataDeletionMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<PublicConfirmDataDeletionMutation>({ document: PublicConfirmDataDeletionDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'PublicConfirmDataDeletion', 'mutation', variables);
    },
    SegmentsForList(variables: SegmentsForListQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<SegmentsForListQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<SegmentsForListQuery>({ document: SegmentsForListDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'SegmentsForList', 'query', variables);
    },
    SegmentsDetail(variables: SegmentsDetailQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<SegmentsDetailQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<SegmentsDetailQuery>({ document: SegmentsDetailDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'SegmentsDetail', 'query', variables);
    },
    SegmentsCreate(variables: SegmentsCreateMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<SegmentsCreateMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<SegmentsCreateMutation>({ document: SegmentsCreateDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'SegmentsCreate', 'mutation', variables);
    },
    SegmentsUpdate(variables: SegmentsUpdateMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<SegmentsUpdateMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<SegmentsUpdateMutation>({ document: SegmentsUpdateDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'SegmentsUpdate', 'mutation', variables);
    },
    SegmentsDelete(variables: SegmentsDeleteMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<SegmentsDeleteMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<SegmentsDeleteMutation>({ document: SegmentsDeleteDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'SegmentsDelete', 'mutation', variables);
    },
    SubscribersPage(variables: SubscribersPageQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<SubscribersPageQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<SubscribersPageQuery>({ document: SubscribersPageDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'SubscribersPage', 'query', variables);
    },
    SubscribersDetail(variables: SubscribersDetailQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<SubscribersDetailQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<SubscribersDetailQuery>({ document: SubscribersDetailDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'SubscribersDetail', 'query', variables);
    },
    SubscribersAdd(variables: SubscribersAddMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<SubscribersAddMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<SubscribersAddMutation>({ document: SubscribersAddDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'SubscribersAdd', 'mutation', variables);
    },
    SubscribersUpdate(variables: SubscribersUpdateMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<SubscribersUpdateMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<SubscribersUpdateMutation>({ document: SubscribersUpdateDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'SubscribersUpdate', 'mutation', variables);
    },
    SubscribersUnsubscribe(variables: SubscribersUnsubscribeMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<SubscribersUnsubscribeMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<SubscribersUnsubscribeMutation>({ document: SubscribersUnsubscribeDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'SubscribersUnsubscribe', 'mutation', variables);
    },
    SubscribersResubscribe(variables: SubscribersResubscribeMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<SubscribersResubscribeMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<SubscribersResubscribeMutation>({ document: SubscribersResubscribeDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'SubscribersResubscribe', 'mutation', variables);
    },
    SubscribersDelete(variables: SubscribersDeleteMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<SubscribersDeleteMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<SubscribersDeleteMutation>({ document: SubscribersDeleteDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'SubscribersDelete', 'mutation', variables);
    },
    SubscribersBulk(variables: SubscribersBulkMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<SubscribersBulkMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<SubscribersBulkMutation>({ document: SubscribersBulkDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'SubscribersBulk', 'mutation', variables);
    },
    TemplatesGallery(variables: TemplatesGalleryQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<TemplatesGalleryQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<TemplatesGalleryQuery>({ document: TemplatesGalleryDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'TemplatesGallery', 'query', variables);
    },
    TemplatesEditor(variables: TemplatesEditorQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<TemplatesEditorQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<TemplatesEditorQuery>({ document: TemplatesEditorDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'TemplatesEditor', 'query', variables);
    },
    TemplatesBrandDefaults(variables: TemplatesBrandDefaultsQueryVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<TemplatesBrandDefaultsQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<TemplatesBrandDefaultsQuery>({ document: TemplatesBrandDefaultsDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'TemplatesBrandDefaults', 'query', variables);
    },
    TemplatesCreate(variables: TemplatesCreateMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<TemplatesCreateMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<TemplatesCreateMutation>({ document: TemplatesCreateDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'TemplatesCreate', 'mutation', variables);
    },
    TemplatesRename(variables: TemplatesRenameMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<TemplatesRenameMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<TemplatesRenameMutation>({ document: TemplatesRenameDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'TemplatesRename', 'mutation', variables);
    },
    TemplatesUpdateContent(variables: TemplatesUpdateContentMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<TemplatesUpdateContentMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<TemplatesUpdateContentMutation>({ document: TemplatesUpdateContentDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'TemplatesUpdateContent', 'mutation', variables);
    },
    TemplatesDuplicate(variables: TemplatesDuplicateMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<TemplatesDuplicateMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<TemplatesDuplicateMutation>({ document: TemplatesDuplicateDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'TemplatesDuplicate', 'mutation', variables);
    },
    TemplatesDelete(variables: TemplatesDeleteMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<TemplatesDeleteMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<TemplatesDeleteMutation>({ document: TemplatesDeleteDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'TemplatesDelete', 'mutation', variables);
    },
    TemplatesUseInCampaign(variables: TemplatesUseInCampaignMutationVariables, requestHeaders?: GraphQLClientRequestHeaders, signal?: RequestInit['signal']): Promise<TemplatesUseInCampaignMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<TemplatesUseInCampaignMutation>({ document: TemplatesUseInCampaignDocument, variables, requestHeaders: { ...requestHeaders, ...wrappedRequestHeaders }, signal }), 'TemplatesUseInCampaign', 'mutation', variables);
    }
  };
}
export type Sdk = ReturnType<typeof getSdk>;