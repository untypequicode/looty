export type Role = 'owner' | 'admin' | 'member' | 'viewer' | 'guest'

export interface User {
  id: string
  email: string
  name: string
  avatar_url?: string | null
  theme?: 'system' | 'light' | 'dark' | null
  /** Thème et couleur pour tous ses espaces (null : comme chaque espace) ; `theme` est le mode clair ou sombre. */
  look?: string | null
  accent?: string | null
  locale?: 'fr' | 'en' | null
  /** Fuseau horaire IANA (heures des e-mails). */
  timezone?: string | null
  /** Rappel par défaut des tâches : minutes avant l'échéance (null : aucun). */
  default_reminder_minutes?: number | null
  is_super_admin?: boolean
  prefs?: Record<string, unknown>
}

export interface Me {
  authenticated: boolean
  user?: User
}

export interface Workspace {
  id: string
  name: string
  role: Role
  created_at?: string
  updated_at?: string
  calendar_color?: string | null
  /** Espace perso du compte courant (seule membre : la personne). */
  personal?: boolean
  /** Thème et couleur choisis par les administrateurs de l'espace (null : défaut de l'instance). */
  theme?: string | null
  accent?: string | null
}

export interface WorkspaceMember {
  user_id: string
  name: string
  email: string
  avatar_url?: string | null
  role: Role
  joined_at?: string
  role_id?: string | null
  role_name?: string | null
  role_color?: string | null
  group_tasks?: boolean | null
}

export interface Label {
  id: string
  board_id: string
  name: string
  color: string
}

export interface BoardAutomation {
  on_complete_move_to?: string | null
  apply_to_subtasks?: boolean
  auto_validate_on_move?: boolean
}

/** Module d'un tableau ; `blocked` : pourquoi il ne peut pas être activé. */
export interface BoardExtension {
  key: 'github' | 'email' | 'webhook' | 'workflow'
  active: boolean
  blocked?: 'not_configured' | 'admins_only'
  count?: number
  last_activity_at?: string | null
  error?: string | null
}

export interface BoardSummary {
  id: string
  workspace_id: string
  name: string
  /** Élément personnel : seule cette personne le voit (GLOSSARY). */
  private_to?: string | null
  automations?: BoardAutomation
  extensions?: BoardExtension['key'][]
  /** Seuil en jours avant qu'une tâche soit signalée comme dormante (null : désactivé). */
  stale_days?: number | null
  created_at?: string
  updated_at?: string
}

export interface Board extends BoardSummary {
  columns: Column[]
  labels: Label[]
  github?: BoardGithub[]
}

export interface BoardGithub {
  repo_id: number
  repo: string
  private: boolean
  label: string | null
  open_column_id: string | null
  imported: boolean
  last_sync_at: string | null
  last_error: string | null
  labels: string[]
  /** Une issue y est proposée pour chaque nouvelle tâche (un dépôt au plus par tableau). */
  new_tasks: boolean
  /** Dépôt public suivi sans l'application : seules les issues et réponses qu'on y publie quittent Looty. */
  followed: boolean
}

export interface Column {
  id: string
  board_id: string
  name: string
  position: number
  /** Limite indicative de tâches dans la colonne (hors sous-tâches et colonne « Terminé »). */
  wip_limit?: number | null
  tasks: Task[]
}

export type Priority = 0 | 1 | 2 | 3 | 4

/** L'autre bout d'une dépendance, parfois dans un autre tableau. */
export interface TaskRef { id: string; title: string; is_completed: boolean; board_id: string }

export interface Task {
  id: string
  column_id: string
  parent_id?: string | null
  title: string
  description?: string | null
  position: number
  priority: Priority
  start_date?: string | null
  due_date?: string | null
  /** Événement lié (créneau) et occurrence. */
  event_id?: string | null
  event_start?: string | null
  is_per_person: boolean
  require_all_validations: boolean
  is_completed: boolean
  labels: Label[]
  assignees: string[]
  validations: string[]
  /** Sous-ensemble de `validations` : assignés qui ne feront pas la tâche (résolue, pas validée). */
  wont_do?: string[]
  /** Groupes reliés : la tâche suit leurs membres. */
  groups?: string[]
  /** Dépendances (GLOSSARY) : à lire avec `utils/taskLinks`. */
  blocked_by?: TaskRef[]
  blocks?: TaskRef[]
  /** Élément personnel : seule cette personne la voit (GLOSSARY). */
  private_to?: string | null
  previous_column_id?: string | null
  /** Répétition : terminée, la tâche crée sa prochaine occurrence. */
  repeat?: TaskRepeat | null
  /** Rappels avant l'échéance : absent = rappel par défaut de chaque personne, [] = aucun. */
  reminders?: TaskReminder[] | null
  github?: { number: number; url: string; repo: string; state_by: string | null; parent?: string | null; followed: boolean; state: 'open' | 'closed' }
  /** Nom du webhook entrant qui a créé la tâche. */
  webhook?: string
  /** Tâche créée depuis un mail. */
  from_mail?: boolean
  /** Dernière entrée dans la colonne actuelle (extension « Flux de travail »). */
  entered_column_at?: string
  /** Fin de la tâche ; absente pour une tâche terminée avant que Looty ne garde cette date. */
  completed_at?: string | null
  created_at?: string
  updated_at?: string
}

export interface TaskReminder { before?: number; at?: string }

export type TaskRepeat = 'daily' | 'weekly' | 'biweekly' | 'monthly' | 'yearly'

export interface Page {
  id: string
  workspace_id: string
  /** Élément personnel : seule cette personne la voit (GLOSSARY). */
  private_to?: string | null
  parent_id?: string | null
  icon?: string | null
  title: string
  content?: string | null
  created_by?: string
  updated_by?: string | null
  position: number
  created_at?: string
  updated_at?: string
  share_token?: string | null
  is_public?: boolean | null
  /** Projet porté par la page (LaTeX, site, notebook). */
  project_id?: string | null
  project_kind?: 'site' | 'latex' | 'notebook' | null
  /** Vue à l'ouverture : texte ou canevas. */
  default_view?: 'doc' | 'canvas' | 'slides' | 'portal'
  /** Éléments du canevas de la page. */
  canvas_count?: number
  slides_preview_at?: string | null
  /** Présentation marquée « modèle » : proposée à tout l'espace à la création d'une présentation (#533). */
  is_template?: boolean
  /** Permissions particulières (membres ou invités). */
  has_permissions?: boolean
  is_favorite?: boolean
  view_count?: number | null
  last_viewed_at?: string | null
  total_view_count?: number | null
  can_edit?: boolean
  can_manage?: boolean
  /** Sous-pages permises par un partage (invités, rôles sans création de documents). */
  can_add_child?: boolean
}

export interface TaskActivity {
  id: string
  task_id: string
  user_id: string
  activity_type: string
  old_value?: any
  new_value?: any
  created_at: string
  /** Client MCP qui a agi pour la personne (« Ethan, via Claude »). */
  via?: string | null
}

export interface TaskAttachment {
  id: string
  task_id: string
  uploaded_by: string
  filename: string
  file_path: string
  mime_type?: string | null
  size_bytes?: number | null
  created_at: string
}

export interface TaskComment {
  id: string
  task_id: string
  user_id: string
  content: string
  created_at: string
  updated_at: string
  /** Commentaire de l'issue : auteur et adresse sur GitHub. */
  github_login?: string | null
  github_url?: string | null
}

export interface Notification {
  id: string
  workspace_id: string
  actor_id?: string | null
  actor_name?: string | null
  kind: 'mention' | 'assigned' | 'comment' | string
  target: string
  data: Record<string, any>
  read_at?: string | null
  created_at: string
}

export interface MyTask {
  id: string
  title: string
  due_date?: string | null
  priority: Priority
  is_completed: boolean
  board_id: string
  board_name: string
  column_name: string
  updated_at: string
  is_per_person: boolean
  assigned_to_me: boolean
  /** Tâche individuelle : ma part est faite, d'autres n'ont pas fini. */
  done_by_me: boolean
  /** Attend une autre tâche encore ouverte. */
  is_blocked: boolean
  assignees: string[]
  labels: { id: string; name: string; color: string }[]
}

export interface SearchResult {
  id: string
  title: string
  /** `event` : événement de l'espace ; `calendar_event` : occurrence d'un calendrier intégré. */
  type: 'page' | 'board' | 'project' | 'task' | 'event' | 'calendar_event' | 'file' | 'folder' | 'study'
  icon?: string | null
  snippet?: string | null
  parent_id?: string | null
  /** Début d'un événement. */
  date?: string | null
  /** Dossier d'un fichier du Drive. */
  folder?: string | null
  /** Mot-clé de l'élément qui correspond à la recherche. */
  keyword?: string | null
  /** Chemin affichable : pages parentes, tableau d'une tâche, calendrier d'un événement. */
  path?: string[]
}

export interface Presence {
  user_id: string
  /** `page:<id>`, `board:<id>`, `task:<id>`, un écran (`home`, `calendar`…) ou `hidden`. */
  location: string
  updated_at: number
  status?: 'active' | 'idle'
  /** Depuis quand (ms) la personne est à cet endroit. */
  since?: number
  /** Membre que la personne suit (mode suivi). */
  following?: string | null
}
