import { describe, expect, it } from 'vitest';
import { rankSearchResults } from './search-ranking';

describe('rankSearchResults', () => {
  it('promotes exact and prefix matches ahead of everything else', () => {
    const items = [
      { title: '假期工具', id: 'a' }, // 名称包含
      { title: '旅行', id: 'b' }, // 完全匹配
      { title: '假期旅行计划', id: 'c' }, // 名称包含
      { title: '旅行助手', id: 'd' }, // 前缀
    ];
    expect(rankSearchResults(items, '旅行').map((item) => item.id)).toEqual(['b', 'd', 'a', 'c']);
  });

  it('keeps backend level order stable for non-literal matches (alias/pinyin)', () => {
    // 后端已按等级排序：名称包含在前、拼音在后；前端不应打乱这一相对顺序。
    const items = [
      { title: '假期旅行计划', id: 'contains' },
      { title: '行程工具', id: 'alias' },
      { title: '绿荫', id: 'pinyin' },
    ];
    expect(rankSearchResults(items, '旅行').map((item) => item.id)).toEqual([
      'contains',
      'alias',
      'pinyin',
    ]);
  });

  it('is case-insensitive and tolerant of empty query', () => {
    const items = [{ title: 'Notes' }, { title: 'notes pro' }];
    expect(rankSearchResults(items, 'notes').map((item) => item.title)).toEqual([
      'Notes',
      'notes pro',
    ]);
    expect(rankSearchResults([{ title: '任意' }], '')).toEqual([{ title: '任意' }]);
  });
});
