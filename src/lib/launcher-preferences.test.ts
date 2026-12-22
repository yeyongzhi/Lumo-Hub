import { describe, expect, it } from 'vitest';
import { fixedLaunchSetIds, fixedResourceIds, launcherOrder } from './launcher-preferences';

describe('launcher-preferences', () => {
  it('reads fixed launch set ids and ignores malformed entries', () => {
    expect(fixedLaunchSetIds({ 'lumo-launcher-fixed-sets': ['a', 1, 'b'] })).toEqual(['a', 'b']);
    expect(fixedLaunchSetIds(undefined)).toEqual([]);
    expect(fixedLaunchSetIds({ 'lumo-launcher-fixed-sets': 'bad' })).toEqual([]);
  });

  it('keeps resource fixed ids untouched by set ids', () => {
    const client = {
      'lumo-launcher-fixed-items': ['resource-1'],
      'lumo-launcher-fixed-sets': ['set-1'],
    };
    expect(fixedResourceIds(client)).toEqual(['resource-1']);
    expect(fixedLaunchSetIds(client)).toEqual(['set-1']);
  });

  it('appends the launch set section to legacy panel orders', () => {
    expect(
      launcherOrder({ 'lumo-launcher-order': ['recent', 'pinned', 'common', 'resource'] }),
    ).toEqual(['recent', 'pinned', 'common', 'resource', 'sets']);
    expect(launcherOrder(undefined)).toEqual(['recent', 'pinned', 'sets', 'common', 'resource']);
  });
});
