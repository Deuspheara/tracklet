// Generated from the model by `bun run api`. Do not edit.
import type { Line } from "./generated";

/** A rich text as read: send `version` back when replacing it. */
export interface RichValue {
  lines: Line[];
  version: string;
}

export interface WorkspaceRecord {
  id: string;
  name: string;
  slug: string;
  created_at: number;
}

export interface TeamRecord {
  id: string;
  name: string;
  key: string;
  created_at: number;
}

export interface UserRecord {
  id: string;
  name: string;
  email: string;
  color: string;
  kind: number;
  created_at: number;
}

export interface MembershipRecord {
  id: string;
  user_id: string;
  team_id: string | null;
  role: number;
}

export interface WorkflowStateRecord {
  id: string;
  team_id: string;
  name: string;
  kind: number;
  position: string;
  color: string;
}

export interface IssueRecord {
  id: string;
  team_id: string;
  number: number;
  title: string;
  description: RichValue;
  state_id: string;
  priority: number;
  assignee_id: string | null;
  delegate_agent_id: string | null;
  label_ids: string[];
  estimate: number | null;
  due_date: number | null;
  parent_id: string | null;
  project_id: string | null;
  cycle_id: string | null;
  sort_key: string;
  creator_id: string;
  created_at: number;
  archived_at: number | null;
}

export interface IssueRelationRecord {
  id: string;
  team_id: string;
  issue_id: string;
  related_issue_id: string;
  kind: number;
}

export interface LabelRecord {
  id: string;
  team_id: string | null;
  name: string;
  color: string;
}

export interface ProjectRecord {
  id: string;
  name: string;
  summary: string;
  state: number;
  lead_id: string | null;
  start_date: number | null;
  target_date: number | null;
  color: string;
  archived_at: number | null;
}

export interface CycleRecord {
  id: string;
  team_id: string;
  number: number;
  name: string;
  starts_at: number;
  ends_at: number;
}

export interface CommentRecord {
  id: string;
  team_id: string;
  issue_id: string;
  author_id: string;
  body: RichValue;
  parent_id: string | null;
  created_at: number;
}

export interface IssueHistoryRecord {
  id: string;
  team_id: string;
  issue_id: string;
  actor_id: string;
  field: string;
  from_value: string | null;
  to_value: string | null;
  created_at: number;
}

export interface NotificationRecord {
  id: string;
  user_id: string;
  kind: number;
  issue_id: string | null;
  actor_id: string;
  read_at: number | null;
  created_at: number;
}

export interface ViewRecord {
  id: string;
  owner_id: string;
  team_id: string | null;
  name: string;
  filter: string;
  shared: boolean;
}

export interface AttachmentRecord {
  id: string;
  team_id: string;
  issue_id: string;
  filename: string;
  size: number;
  content_type: string;
  s3_key: string;
  creator_id: string;
  created_at: number;
}

export interface MilestoneRecord {
  id: string;
  project_id: string;
  name: string;
  description: string | null;
  target_date: number | null;
  sort_key: string;
  completed_at: number | null;
}

export interface ProjectUpdateRecord {
  id: string;
  project_id: string;
  author_id: string;
  health: number;
  body: string;
  created_at: number;
}

export interface IssueMilestoneRecord {
  id: string;
  team_id: string;
  issue_id: string;
  milestone_id: string | null;
}

export interface ProjectMemberRecord {
  id: string;
  project_id: string;
  user_id: string;
}

export interface ProjectTeamRecord {
  id: string;
  project_id: string;
  team_id: string;
}

export interface CycleRuleRecord {
  id: string;
  team_id: string;
  cadence_weeks: number;
  auto_start: boolean;
  cooldown_days: number;
  rollover: boolean;
}

export interface NotificationStateRecord {
  id: string;
  user_id: string;
  notification_id: string;
  snoozed_until: number | null;
  archived_at: number | null;
}

export interface TeamEstimateRecord {
  id: string;
  team_id: string;
  scale: number;
}

export interface ReactionRecord {
  id: string;
  team_id: string;
  issue_id: string;
  comment_id: string | null;
  user_id: string;
  emoji: string;
  created_at: number;
}

export interface IssueTemplateRecord {
  id: string;
  team_id: string | null;
  name: string;
  title: string;
  description: string;
  priority: number;
  state_id: string | null;
  assignee_id: string | null;
  label_ids: string[];
  project_id: string | null;
  estimate: number | null;
  sub_issues: string;
  created_at: number;
}

export interface InitiativeRecord {
  id: string;
  name: string;
  summary: string;
  description: string;
  status: number;
  owner_id: string | null;
  target_date: number | null;
  color: string;
  created_at: number;
  archived_at: number | null;
}

export interface InitiativeProjectRecord {
  id: string;
  initiative_id: string;
  project_id: string;
}

export interface InitiativeUpdateRecord {
  id: string;
  initiative_id: string;
  author_id: string;
  health: number;
  body: string;
  created_at: number;
}

export interface GitLinkRecord {
  id: string;
  team_id: string;
  issue_id: string;
  source_id: string;
  kind: number;
  repo: string;
  number: number;
  reference: string;
  title: string;
  url: string;
  state: number;
  closing: boolean;
  created_at: number;
  source_updated_at: number;
}

export interface IssueActivityRecord {
  id: string;
  team_id: string;
  issue_id: string;
  updated_at: number;
  state_since: number;
}

export interface TeamAutomationRecord {
  id: string;
  team_id: string;
  close_after_days: number;
  archive_after_days: number;
}

export interface IssueTrashRecord {
  id: string;
  team_id: string;
  issue_id: string;
  deleted_at: number;
}

export interface TeamTriageRecord {
  id: string;
  team_id: string;
  enabled: boolean;
  require_priority: boolean;
}

export interface IssueTriageRecord {
  id: string;
  team_id: string;
  issue_id: string;
  snoozed_until: number | null;
}

export interface TeamDisplayRecord {
  id: string;
  team_id: string;
  display: string;
}

export interface ProjectPlanRecord {
  id: string;
  project_id: string;
  priority: number;
  label_ids: string[];
}

export interface ProjectDependencyRecord {
  id: string;
  project_id: string;
  blocker_id: string;
}

export interface RecurringIssueRecord {
  id: string;
  team_id: string;
  title: string;
  description: string;
  priority: number;
  assignee_id: string | null;
  label_ids: string[];
  project_id: string | null;
  estimate: number | null;
  unit: number;
  every: number;
  anchor: number;
  last_due: number;
  creator_id: string;
  created_at: number;
}

export interface ReminderRecord {
  id: string;
  user_id: string;
  issue_id: string;
  due_at: number;
  queue_id: string;
  created_at: number;
}

export interface EmailPrefsRecord {
  id: string;
  user_id: string;
  queue_id: string;
  enabled: boolean;
  digest: boolean;
  kinds: number;
}

export interface DocumentRecord {
  id: string;
  team_id: string | null;
  project_id: string | null;
  issue_id: string | null;
  title: string;
  content: RichValue;
  creator_id: string;
  created_at: number;
  archived_at: number | null;
  is_template: boolean;
}

export interface DocumentVersionRecord {
  id: string;
  team_id: string | null;
  document_id: string;
  title: string;
  content: RichValue;
  author_id: string;
  created_at: number;
}

export interface DocumentCommentRecord {
  id: string;
  team_id: string | null;
  document_id: string;
  author_id: string;
  parent_id: string | null;
  quote: string;
  offset: number;
  body: string;
  resolved_at: number | null;
  created_at: number;
}

export interface DocumentSubscriptionRecord {
  id: string;
  user_id: string;
  document_id: string;
}

export interface SavedDraftRecord {
  id: string;
  user_id: string;
  data: string;
  updated_at: number;
}

export interface CycleAutoAddRecord {
  id: string;
  team_id: string;
  started: boolean;
  completed: boolean;
}

export interface CycleNoteRecord {
  id: string;
  team_id: string;
  cycle_id: string;
  description: string;
}

export interface InitiativePlanRecord {
  id: string;
  initiative_id: string;
  parent_id: string | null;
  priority: number;
  label_ids: string[];
}

export interface DashboardRecord {
  id: string;
  name: string;
  tiles: string;
  creator_id: string;
  created_at: number;
}

export interface TeamProfileRecord {
  id: string;
  team_id: string;
  parent_id: string | null;
  inherits: number;
  icon: string;
  color: string;
}

export interface CycleArchiveRecord {
  id: string;
  team_id: string;
  cycle_id: string;
  archived_at: number;
}

export interface FavoriteRecord {
  id: string;
  user_id: string;
  kind: number;
  target_id: string;
  label: string;
  created_at: number;
}

export interface ExternalLinkRecord {
  id: string;
  team_id: string;
  issue_id: string;
  source_id: string;
  provider: string;
  kind: number;
  repo: string;
  number: number;
  reference: string;
  title: string;
  url: string;
  state: number;
  closing: boolean;
  created_at: number;
  source_updated_at: number;
}

export interface IssueWorkspaceRecord {
  id: string;
  team_id: string;
  issue_id: string;
  user_id: string;
  branch: string;
  repo: string;
  status: number;
  created_at: number;
  updated_at: number;
}

export interface IssueDescriptionVersionRecord {
  id: string;
  team_id: string;
  issue_id: string;
  author_id: string;
  text: string;
  created_at: number;
  updated_at: number;
}

export interface IssueSubscriptionRecord {
  id: string;
  user_id: string;
  issue_id: string;
  subscribed: boolean;
  updated_at: number;
}

export interface UserAvatarRecord {
  id: string;
  user_id: string;
  character: string;
  face: string;
}

export interface ProjectIconRecord {
  id: string;
  project_id: string;
  icon: string;
}

export interface UserBlockRecord {
  id: string;
  user_id: string;
  blocked_id: string;
  created_at: number;
}

export interface IssueCheckpointRecord {
  id: string;
  team_id: string;
  issue_id: string;
  user_id: string;
  step: string;
  next: string;
  tests: string;
  not_verified: string;
  pr_url: string;
  capture_url: string;
  created_at: number;
  updated_at: number;
}

/** Row types by the name the API knows them by. */
export interface Records {
  workspace: WorkspaceRecord;
  team: TeamRecord;
  user: UserRecord;
  membership: MembershipRecord;
  workflow_state: WorkflowStateRecord;
  issue: IssueRecord;
  issue_relation: IssueRelationRecord;
  label: LabelRecord;
  project: ProjectRecord;
  cycle: CycleRecord;
  comment: CommentRecord;
  issue_history: IssueHistoryRecord;
  notification: NotificationRecord;
  view: ViewRecord;
  attachment: AttachmentRecord;
  milestone: MilestoneRecord;
  project_update: ProjectUpdateRecord;
  issue_milestone: IssueMilestoneRecord;
  project_member: ProjectMemberRecord;
  project_team: ProjectTeamRecord;
  cycle_rule: CycleRuleRecord;
  notification_state: NotificationStateRecord;
  team_estimate: TeamEstimateRecord;
  reaction: ReactionRecord;
  issue_template: IssueTemplateRecord;
  initiative: InitiativeRecord;
  initiative_project: InitiativeProjectRecord;
  initiative_update: InitiativeUpdateRecord;
  git_link: GitLinkRecord;
  issue_activity: IssueActivityRecord;
  team_automation: TeamAutomationRecord;
  issue_trash: IssueTrashRecord;
  team_triage: TeamTriageRecord;
  issue_triage: IssueTriageRecord;
  team_display: TeamDisplayRecord;
  project_plan: ProjectPlanRecord;
  project_dependency: ProjectDependencyRecord;
  recurring_issue: RecurringIssueRecord;
  reminder: ReminderRecord;
  email_prefs: EmailPrefsRecord;
  document: DocumentRecord;
  document_version: DocumentVersionRecord;
  document_comment: DocumentCommentRecord;
  document_subscription: DocumentSubscriptionRecord;
  saved_draft: SavedDraftRecord;
  cycle_auto_add: CycleAutoAddRecord;
  cycle_note: CycleNoteRecord;
  initiative_plan: InitiativePlanRecord;
  dashboard: DashboardRecord;
  team_profile: TeamProfileRecord;
  cycle_archive: CycleArchiveRecord;
  favorite: FavoriteRecord;
  external_link: ExternalLinkRecord;
  issue_workspace: IssueWorkspaceRecord;
  issue_description_version: IssueDescriptionVersionRecord;
  issue_subscription: IssueSubscriptionRecord;
  user_avatar: UserAvatarRecord;
  project_icon: ProjectIconRecord;
  user_block: UserBlockRecord;
  issue_checkpoint: IssueCheckpointRecord;
}
