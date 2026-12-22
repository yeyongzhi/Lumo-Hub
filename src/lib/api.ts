import { rankSearchResults } from './search-ranking';
import { findTools } from './tools';
import { invoke } from '@tauri-apps/api/core';
import type { ResourceKind, LaunchOptions } from './types';
import type {
  AppSettings,
  BootstrapInfo,
  Countdown,
  DesktopCard,
  DesktopCardStyle,
  LaunchSet,
  LaunchSetInput,
  LaunchSetLaunchResult,
  Note,
  Resource,
  ResourceGroup,
  ScanCandidate,
  SearchResult,
  Sticky,
  TrashItem,
  BackupStatus,
  BackupInspection,
} from './types';

export const api = {
  findDuplicate: (kind: ResourceKind, target: string, exclude: string | null = null) =>
    invoke<string | null>('find_duplicate', { kind, target, exclude }),
  previewTargets: (paths: string[]) =>
    invoke<{ name: string; target: string; kind: ResourceKind; icon_data: string | null }[]>(
      'preview_targets',
      { paths },
    ),
  saveLaunchOptions: (id: string, options: LaunchOptions) =>
    invoke<void>('save_launch_options', { id, options }),
  readIcon: (path: string) => invoke<string>('read_icon', { path }),
  reorderGroups: (ids: string[]) => invoke<void>('reorder_groups', { ids }),
  resourceHealth: () => invoke<Record<string, boolean>>('resource_health'),
  closeMain: () => invoke<void>('close_main'),
  exportMarkdown: (id: string, path: string) => invoke<void>('export_markdown', { id, path }),
  resourcePublishers: () => invoke<Record<string, string>>('resource_publishers'),
  fetchHomeFeed: (kind: string, city = '') => invoke<unknown>('fetch_home_feed', { kind, city }),
  commonLauncherIcons: () => invoke<Record<string, string>>('common_launcher_icons'),
  launchCommon: (id: string) => invoke<void>('launch_common', { id }),
  searchResources: (query: string) => invoke<SearchResult[]>('search_resources', { query }),
  openStartupView: () => invoke<void>('open_startup_view'),
  openMainPage: (page: string = 'home', id: string | null = null) =>
    invoke<void>('open_main_page', { page, id }),
  showLauncher: () => invoke<void>('show_launcher'),
  hideLauncher: () => invoke<void>('hide_launcher'),
  configureLauncher: (value: AppSettings['launcher']) =>
    invoke<AppSettings>('configure_launcher', { value }),
  setShortcutCapture: (active: boolean) => invoke<void>('set_shortcut_capture', { active }),
  launcherStatus: () => invoke<string | null>('launcher_status'),
  revealResource: (id: string) => invoke<void>('reveal_resource', { id }),
  batchResources: (
    ids: string[],
    action: 'move' | 'delete' | 'favorite' | 'unfavorite',
    groupId: string | null = null,
  ) => invoke<void>('batch_resources', { ids, action, groupId }),
  listTrash: () => invoke<TrashItem[]>('list_trash'),
  restoreTrash: (id: string) => invoke<void>('restore_trash', { id }),
  purgeTrash: (id: string | null) => invoke<void>('purge_trash', { id }),
  autoBackupStatus: () => invoke<BackupStatus>('auto_backup_status'),
  runAutoBackup: () => invoke<string | null>('run_auto_backup'),
  testReminderNotification: () => invoke<string>('test_notification'),
  openNotificationSettings: () => invoke<void>('open_notification_settings'),
  bootstrap: () =>
    invoke<{
      bootstrap: BootstrapInfo;
      settings: AppSettings;
      clean_uninstall: boolean;
      recovery_error: string | null;
    }>('bootstrap_state'),
  recoverDataDirectory: (newPath: string) =>
    invoke<BootstrapInfo>('recover_data_directory', { newPath }),
  cleanUninstall: () => invoke<void>('clean_uninstall'),
  setSetting: (key: keyof AppSettings, value: AppSettings[keyof AppSettings]) =>
    invoke<AppSettings>('set_setting', { key, value }),
  completeWelcome: () => invoke<AppSettings>('complete_welcome'),
  listNotes: () => invoke<Note[]>('list_notes'),
  noteFileIssues: () => invoke<string[]>('note_file_issues'),
  createNote: (title: string, content = '') => invoke<Note>('create_note', { title, content }),
  updateNote: (id: string, title: string, content: string) =>
    invoke<void>('update_note', { id, title, content }),
  deleteNote: (id: string) => invoke<void>('delete_note', { id }),
  listStickies: () => invoke<Sticky[]>('list_stickies'),
  createSticky: (title: string, content = '') =>
    invoke<Sticky>('create_sticky', { title, content }),
  updateSticky: (id: string, title: string, content: string) =>
    invoke<void>('update_sticky', { id, title, content }),
  deleteSticky: (id: string) => invoke<void>('delete_sticky', { id }),
  listCountdowns: () => invoke<Countdown[]>('list_countdowns'),
  createCountdown: (
    value: Pick<Countdown, 'title' | 'description' | 'target_date' | 'repeat_type'>,
  ) => invoke<Countdown>('create_countdown', { value }),
  updateCountdown: (value: Countdown) => invoke<void>('update_countdown', { value }),
  deleteCountdown: (id: string) => invoke<void>('delete_countdown', { id }),
  listResources: () => invoke<Resource[]>('list_resources'),
  listGroups: () => invoke<ResourceGroup[]>('list_groups'),
  createResource: (
    value: Pick<Resource, 'name' | 'kind' | 'target' | 'group_id' | 'aliases'> & {
      allow_duplicate?: boolean;
    },
  ) => invoke<Resource>('create_resource', { value }),
  updateResource: (value: Resource) => invoke<void>('update_resource', { value }),
  deleteResource: (id: string) => invoke<void>('delete_resource', { id }),
  toggleFavorite: (id: string) => invoke<void>('toggle_favorite', { id }),
  createGroup: (name: string) => invoke<ResourceGroup>('create_group', { name }),
  renameGroup: (id: string, name: string) => invoke<void>('rename_group', { id, name }),
  deleteGroup: (id: string) => invoke<void>('delete_group', { id }),
  moveResource: (resourceId: string, groupId: string | null) =>
    invoke<void>('move_resource', { resourceId, groupId }),
  scanApplications: () => invoke<ScanCandidate[]>('scan_applications'),
  importCandidates: (candidates: ScanCandidate[]) =>
    invoke<number>('import_scan_candidates', { candidates }),
  launchResource: (id: string) => invoke<string>('launch_resource', { id }),
  launchResourceElevated: (id: string) => invoke<string>('launch_resource_elevated', { id }),
  relocateResource: (id: string, target: string) =>
    invoke<void>('relocate_resource', { id, target }),
  listLaunchSets: () => invoke<LaunchSet[]>('list_launch_sets'),
  createLaunchSet: (value: LaunchSetInput) => invoke<LaunchSet>('create_launch_set', { value }),
  updateLaunchSet: (id: string, value: LaunchSetInput) =>
    invoke<LaunchSet>('update_launch_set', { id, value }),
  duplicateLaunchSet: (id: string) => invoke<LaunchSet>('duplicate_launch_set', { id }),
  deleteLaunchSet: (id: string) => invoke<void>('delete_launch_set', { id }),
  launchLaunchSet: (id: string) => invoke<LaunchSetLaunchResult>('launch_launch_set', { id }),
  search: async (query: string): Promise<SearchResult[]> =>
    rankSearchResults(
      [
        ...findTools(query).map((t) => ({
          id: 'tool:' + t.id,
          title: t.title,
          subtitle: '内置工具 · ' + t.description,
          kind: 'resource' as const,
        })),
        ...(await invoke<SearchResult[]>('search_all', { query })),
      ],
      query,
    ),
  moveDataDirectory: (newPath: string) => invoke<BootstrapInfo>('move_data_directory', { newPath }),
  restoreDefaultDataDirectory: () => invoke<BootstrapInfo>('restore_default_data_directory'),
  exportBackup: (destination: string) => invoke<void>('export_backup', { destination }),
  inspectBackup: (source: string) => invoke<BackupInspection>('inspect_backup', { source }),
  openBackupFolder: () => invoke<string>('open_backup_folder'),
  restoreBackup: (source: string) => invoke<void>('restore_backup', { source }),
  listDesktopCards: () => invoke<DesktopCard[]>('desktop_cards_list'),
  getDesktopCard: (id: string) =>
    invoke<[DesktopCard, Pick<DesktopCard, 'id' | 'title'>[]]>('desktop_cards_get', { id }),
  createDesktopCard: (title?: string, icon?: string | null, emoji?: string | null) =>
    invoke<DesktopCard>('desktop_cards_create', {
      title: title ?? null,
      icon: icon ?? null,
      emoji: emoji ?? null,
    }),
  renameDesktopCard: (id: string, title: string) =>
    invoke<void>('desktop_cards_rename', { id, title }),
  updateDesktopCardIdentity: (
    id: string,
    title: string,
    icon: string | null,
    emoji: string | null,
  ) => invoke<void>('desktop_cards_update_identity', { id, title, icon, emoji }),
  setDesktopCardLocked: (id: string, locked: boolean) =>
    invoke<void>('desktop_cards_set_locked', { id, locked }),
  deleteDesktopCard: (id: string) => invoke<void>('desktop_cards_delete', { id }),
  addDesktopCardItems: (id: string, paths: string[]) =>
    invoke<number>('desktop_cards_add_items', { id, paths }),
  dropDesktopCardItems: (id: string, paths: string[], removeOriginalShortcuts: boolean) =>
    invoke<{ added: number; errors: string[] }>('desktop_cards_drop_items', {
      id,
      paths,
      removeOriginalShortcuts,
    }),
  removeDesktopCardItem: (id: string, itemId: string) =>
    invoke<void>('desktop_cards_remove_item', { id, itemId }),
  relocateDesktopCardItem: (id: string, itemId: string, path: string) =>
    invoke<void>('desktop_cards_relocate_item', { id, itemId, path }),
  openDesktopCardItem: (id: string, itemId: string) =>
    invoke<void>('desktop_cards_open_item', { id, itemId }),
  revealDesktopCardItem: (id: string, itemId: string) =>
    invoke<void>('desktop_cards_reveal_item', { id, itemId }),
  desktopCardTargetAt: (id: string, x: number, y: number) =>
    invoke<string | null>('desktop_cards_target_at', { id, x, y }),
  moveDesktopCardItems: (id: string, itemIds: string[], destinationId: string, beforeId?: string) =>
    invoke<void>('desktop_cards_move_items', {
      id,
      itemIds,
      destinationId,
      beforeId: beforeId ?? null,
    }),
  saveDesktopCardGeometry: (x: number, y: number, width: number, height: number) =>
    invoke<void>('desktop_cards_save_geometry', { x, y, width, height }),
  setDesktopCardStyle: (id: string, style: DesktopCardStyle) =>
    invoke<void>('desktop_cards_set_style', { id, style }),
  setDesktopCardVisibility: (id: string, visible: boolean) =>
    invoke<void>('desktop_cards_set_visibility', { id, visible }),
  setDesktopCardGeometry: (id: string, x: number, y: number, width: number, height: number) =>
    invoke<void>('desktop_cards_set_geometry', { id, x, y, width, height }),
  reorderDesktopCards: (ids: string[]) => invoke<void>('desktop_cards_reorder', { ids }),
  reorderDesktopCardItems: (id: string, itemIds: string[]) =>
    invoke<void>('desktop_cards_reorder_items', { id, itemIds }),
  openDesktopCardStorageFolder: () => invoke<string>('desktop_cards_open_storage_folder'),
  setDesktopCardInteractive: (active: boolean) =>
    invoke<void>('desktop_cards_set_interactive', { active }),
  syncDesktopCards: () => invoke<void>('desktop_cards_sync'),
  avoidDesktopCardOverlap: () => invoke<void>('desktop_cards_avoid_overlap'),
  resetDesktopCardPosition: (id: string) => invoke<void>('desktop_cards_reset_position', { id }),
};
