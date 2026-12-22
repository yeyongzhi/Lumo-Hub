import type { LaunchSet, Resource, ResourceKind } from './types';

export type PanelActionId =
  | 'open'
  | 'reveal'
  | 'copy'
  | 'favorite'
  | 'unfavorite'
  | 'elevate'
  | 'view'
  | 'copy-title'
  | 'pin-set'
  | 'unpin-set'
  | 'edit-set';

export interface PanelAction {
  id: PanelActionId;
  label: string;
}

/** 管理员启动仅对明确为 EXE 的本地应用开放；快捷方式与 UWP 目标不提供提权入口。 */
export function supportsElevation(item: Pick<Resource, 'kind' | 'target'>): boolean {
  return item.kind === 'app' && /\.exe$/i.test(item.target);
}

export function kindLabel(kind: ResourceKind | string): string {
  return kind === 'app'
    ? '应用'
    : kind === 'web'
      ? '网页'
      : kind === 'file'
        ? '文件'
        : kind === 'note'
          ? '笔记'
          : kind === 'sticky'
            ? '便签'
            : kind === 'countdown'
              ? '倒数日'
              : kind === 'launch_set'
                ? '应用组'
                : '';
}

/** 资源类结果的操作清单：打开为默认动作，其余按能力生成。 */
export function resourceActions(item: Resource, isFavorite: boolean): PanelAction[] {
  const actions: PanelAction[] = [{ id: 'open', label: '打开' }];
  if (item.kind !== 'web') actions.push({ id: 'reveal', label: '打开所在位置' });
  actions.push({ id: 'copy', label: item.kind === 'web' ? '复制网址' : '复制路径' });
  actions.push({
    id: isFavorite ? 'unfavorite' : 'favorite',
    label: isFavorite ? '取消收藏' : '收藏',
  });
  if (supportsElevation(item)) actions.push({ id: 'elevate', label: '以管理员身份打开' });
  return actions;
}

/** 内容类结果（笔记/便签/倒数日）的操作清单。 */
export function contentActions(
  kind: 'note' | 'sticky' | 'countdown',
  title: string,
): PanelAction[] {
  const actions: PanelAction[] = [{ id: 'view', label: kind === 'note' ? '打开笔记' : '查看' }];
  if (kind === 'note') actions.push({ id: 'copy-title', label: '复制标题' });
  void title;
  return actions;
}

/** 应用组结果的操作清单（应用组功能已实装）。 */
export function launchSetActions(
  set: Pick<LaunchSet, 'id' | 'name'>,
  pinned: boolean,
): PanelAction[] {
  const actions: PanelAction[] = [
    { id: 'open', label: '启动全部成员' },
    { id: pinned ? 'unpin-set' : 'pin-set', label: pinned ? '从固定项移除' : '固定到快捷面板' },
    { id: 'edit-set', label: '在应用库中编辑' },
  ];
  void set.name;
  return actions;
}
