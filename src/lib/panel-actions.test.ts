import { describe, expect, it } from 'vitest';
import {
  contentActions,
  launchSetActions,
  resourceActions,
  supportsElevation,
} from './panel-actions';
import type { Resource } from './types';

function resource(overrides: Partial<Resource>): Resource {
  return {
    id: 'r1',
    name: '示例',
    kind: 'app',
    target: 'C:/app.exe',
    group_id: null,
    is_favorite: false,
    icon_path: null,
    icon_data: null,
    aliases: '',
    usage_count: 0,
    last_opened_at: null,
    created_at: '',
    updated_at: '',
    ...overrides,
  };
}

describe('supportsElevation', () => {
  it('only offers elevation for EXE apps', () => {
    expect(supportsElevation(resource({ kind: 'app', target: 'C:/app.exe' }))).toBe(true);
    expect(supportsElevation(resource({ kind: 'app', target: 'C:/APP.EXE' }))).toBe(true);
    expect(supportsElevation(resource({ kind: 'app', target: 'C:/link.lnk' }))).toBe(false);
    expect(supportsElevation(resource({ kind: 'app', target: 'C:/doc.txt' }))).toBe(false);
    expect(supportsElevation(resource({ kind: 'web', target: 'https://example.com' }))).toBe(false);
    expect(supportsElevation(resource({ kind: 'file', target: 'C:/app.exe' }))).toBe(false);
  });
});

describe('resourceActions', () => {
  it('builds per-kind action lists without elevation for unsupported targets', () => {
    const app = resource({ kind: 'app', target: 'C:/app.exe' });
    expect(resourceActions(app, false).map((action) => action.id)).toEqual([
      'open',
      'reveal',
      'copy',
      'favorite',
      'elevate',
    ]);
    const web = resource({ kind: 'web', target: 'https://example.com' });
    expect(resourceActions(web, true).map((action) => action.id)).toEqual([
      'open',
      'copy',
      'unfavorite',
    ]);
    const file = resource({ kind: 'file', target: 'C:/doc.txt' });
    expect(resourceActions(file, false).map((action) => action.id)).toEqual([
      'open',
      'reveal',
      'copy',
      'favorite',
    ]);
  });

  it('labels copy per kind and favorite state', () => {
    const web = resource({ kind: 'web', target: 'https://example.com' });
    expect(resourceActions(web, false).find((action) => action.id === 'copy')?.label).toBe(
      '复制网址',
    );
    const file = resource({ kind: 'file', target: 'C:/doc.txt' });
    expect(resourceActions(file, false).find((action) => action.id === 'copy')?.label).toBe(
      '复制路径',
    );
    expect(resourceActions(web, true).find((action) => action.id === 'unfavorite')?.label).toBe(
      '取消收藏',
    );
  });
});

describe('content and launch set actions', () => {
  it('notes offer open and copy title; stickies and countdowns only view', () => {
    expect(contentActions('note', '标题').map((action) => action.id)).toEqual([
      'view',
      'copy-title',
    ]);
    expect(contentActions('sticky', '标题').map((action) => action.id)).toEqual(['view']);
    expect(contentActions('countdown', '标题').map((action) => action.id)).toEqual(['view']);
  });

  it('launch sets offer launch, pin toggle and edit entry', () => {
    const set = { id: 's1', name: '开始工作' };
    expect(launchSetActions(set, false).map((action) => action.id)).toEqual([
      'open',
      'pin-set',
      'edit-set',
    ]);
    expect(launchSetActions(set, true).find((action) => action.id === 'unpin-set')).toBeDefined();
  });
});
