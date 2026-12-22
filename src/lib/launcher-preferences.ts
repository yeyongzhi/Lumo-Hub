export const launcherSections = [
  { id: 'recent', label: '最近使用' },
  { id: 'pinned', label: '固定项' },
  { id: 'sets', label: '应用组' },
  { id: 'common', label: '系统启动项' },
  { id: 'resource', label: '全部应用' },
] as const;
export function launcherOrder(client?: Record<string, unknown>) {
  const raw = client?.['lumo-launcher-order'];
  const ids = launcherSections.map((item) => item.id) as string[];
  return [
    ...new Set([
      ...(Array.isArray(raw)
        ? raw.filter((id): id is string => typeof id === 'string' && ids.includes(id))
        : []),
      ...ids,
    ]),
  ];
}
export function fixedResourceIds(client?: Record<string, unknown>) {
  const raw = client?.['lumo-launcher-fixed-items'];
  return Array.isArray(raw) ? raw.filter((id): id is string => typeof id === 'string') : [];
}

/** 快捷面板固定展示的应用组 ID 列表；读取时按现存组过滤，避免失效固定项长期残留。 */
export function fixedLaunchSetIds(client?: Record<string, unknown>) {
  const raw = client?.['lumo-launcher-fixed-sets'];
  return Array.isArray(raw) ? raw.filter((id): id is string => typeof id === 'string') : [];
}
