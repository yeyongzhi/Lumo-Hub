/**
 * 前端最终排序：名称完全匹配、前缀优先，其余保持传入顺序。
 * 后端统一搜索已按匹配等级（名称/别名/拼音等）稳定排序，这里只把
 * 字面完全匹配与前缀提到最前，同档内不打乱后端与内置工具的既有顺序。
 */
export function rankSearchResults<T extends { title: string }>(items: T[], query: string): T[] {
  const term = query.trim().toLocaleLowerCase();
  const score = (title: string) => {
    const text = title.toLocaleLowerCase();
    return text === term ? 0 : text.startsWith(term) ? 1 : 2;
  };
  return [...items].sort((a, b) => score(a.title) - score(b.title));
}
