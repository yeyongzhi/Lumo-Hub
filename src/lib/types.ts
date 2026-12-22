export type PageId =
  'home' | 'countdowns' | 'stickies' | 'notes' | 'library' | 'desktop-cards' | 'settings';

export interface DesktopCardItem {
  id: string;
  name: string;
  target: string;
  kind: ResourceKind;
  icon_data: string | null;
  missing: boolean;
  /** 快捷方式存在但无法解析出目标：无法确认，与失效区分。 */
  unresolved: boolean;
  managed: boolean;
  can_relocate: boolean;
  recovery_state: 'reference' | 'stored' | 'interrupted' | 'conflict' | 'missing';
  original_path: string | null;
  /** 条目加入卡片的时间，可用于排序。 */
  created_at: string;
}

export type DesktopCardOpacity = 'frosted' | 'translucent' | 'solid';
export type DesktopCardIconSize = 'small' | 'medium' | 'large';
export interface DesktopCardStyle {
  opacity: DesktopCardOpacity;
  icon_size: DesktopCardIconSize;
}

export interface DesktopCard {
  id: string;
  title: string;
  items: DesktopCardItem[];
  x: number;
  y: number;
  width: number;
  height: number;
  sort_order: number;
  locked: boolean;
  visible_on_desktop: boolean;
  icon: string | null;
  emoji: string | null;
  style: DesktopCardStyle;
}

export interface Note {
  id: string;
  title: string;
  content: string;
  created_at: string;
  updated_at: string;
}

export interface Sticky {
  id: string;
  title: string;
  content: string;
  created_at: string;
  updated_at: string;
}

export interface Countdown {
  id: string;
  title: string;
  description: string | null;
  target_date: string;
  repeat_type: 'once' | 'yearly';
  created_at: string;
  updated_at: string;
}

export type ResourceKind = 'app' | 'web' | 'file';

export interface Resource {
  id: string;
  name: string;
  kind: ResourceKind;
  target: string;
  group_id: string | null;
  is_favorite: boolean;
  icon_path: string | null;
  icon_data: string | null;
  aliases: string;
  usage_count: number;
  last_opened_at: string | null;
  created_at: string;
  updated_at: string;
}

export interface ResourceGroup {
  id: string;
  name: string;
  sort_order: number;
}

export interface LaunchSetItem {
  id: string;
  set_id: string;
  resource_id: string | null;
  name_snapshot: string;
  sort_order: number;
  enabled: boolean;
  /** 当前资源名称；为 null 表示成员已失效（资源被移除）。 */
  resource_name: string | null;
  resource_kind: ResourceKind | null;
}

export interface LaunchSet {
  id: string;
  name: string;
  icon_path: string | null;
  icon_data: string | null;
  description: string;
  is_favorite: boolean;
  autostart: boolean;
  created_at: string;
  updated_at: string;
  items: LaunchSetItem[];
}

export interface LaunchSetItemInput {
  resource_id: string | null;
  name_snapshot?: string;
  enabled?: boolean;
}

export interface LaunchSetInput {
  name: string;
  description?: string;
  is_favorite?: boolean;
  autostart?: boolean;
  items?: LaunchSetItemInput[];
  /** 三态：undefined = 保留现有图标，null = 清除自定义图标，字符串 = 替换为 PNG data URL。 */
  icon_data?: string | null;
}

export interface LaunchSetLaunchResult {
  total: number;
  launched: string[];
  failed: { name: string; error: string }[];
}

export interface ScanCandidate {
  imported: boolean;
  category: 'system' | 'extension' | 'application';
  name: string;
  target: string;
  kind: ResourceKind;
  source: string;
  icon_data: string | null;
  installation_path: string | null;
}

export type HomeWidgetKind =
  | 'clock'
  | 'countdowns'
  | 'sticky'
  | 'note'
  | 'recent'
  | 'weather'
  | 'hitokoto'
  | 'news'
  | 'poetry'
  | 'library'
  | 'quick_launch'
  | 'quick_tools'
  | 'clipboard'
  | 'disk'
  | 'cpu'
  | 'network'
  | 'hardware'
  | 'memory'
  | 'calendar'
  | 'progress'
  | 'time';
export type HomeWidgetSize = '1x1' | '2x1' | '1x2' | '2x2' | '4x1';
export interface HomeWidget {
  id: string;
  kind: HomeWidgetKind;
  size: HomeWidgetSize;
  selected_ids?: string[];
}

export interface ProductSettings {
  close_to_tray: boolean;
  autostart: boolean;
  reminder_hour: number;
  reminders: Record<string, number[]>;
  pinned_stickies: string[];
  tag_catalog: string[];
  note_tags: Record<string, string[]>;
}
export interface AppSettings {
  client?: Record<string, unknown>;
  product: ProductSettings;
  theme_mode: 'light' | 'dark' | 'system';
  appearance_mode: 'solid' | 'glass';
  accent: 'brand' | 'red' | 'orange' | 'yellow' | 'green' | 'blue' | 'indigo' | 'violet';
  font_size: number;
  border_radius: number;
  sidebar_width: number;
  common_launchers: string[];
  welcome_completed: boolean;
  home_layout: HomeWidget[];
  launcher: {
    enabled: boolean;
    shortcut: string;
    minimal_mode: boolean;
    window_width?: number | null;
    window_height?: number | null;
  };
  auto_backup: { enabled: boolean; interval_hours: number; retain: number };
  desktop_cards: {
    enabled: boolean;
    auto_fit: boolean;
    adaptive_height: boolean;
    allow_overlap: boolean;
    item_view: 'grid' | 'list';
    item_icon_size: DesktopCardIconSize;
    show_item_names: boolean;
  };
}

export interface BootstrapInfo {
  data_follows_install?: boolean;
  data_dir: string;
  default_data_dir: string;
}

export interface SearchResult {
  id: string;
  title: string;
  subtitle: string;
  kind: 'note' | 'sticky' | 'countdown' | 'resource' | 'launch_set';
}

export interface TrashItem {
  id: string;
  original_id: string;
  kind: 'note' | 'sticky' | 'countdown';
  title: string;
  deleted_at: string;
}
export interface BackupStatus {
  last_backup: string | null;
  count: number;
  directory: string;
  error: string | null;
}

export interface BackupInspection {
  created_at: string | null;
  app_version: string | null;
  categories: string[];
  file_count: number;
  total_size: number;
  checks_passed: string[];
}

export interface LaunchOptions {
  arguments: string[];
  working_directory: string;
  icon_data: string | null;
}
export interface LaunchScene {
  id: string;
  name: string;
  resource_ids: string[];
}
