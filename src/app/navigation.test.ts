import { describe, expect, it } from 'vitest';
import { isNavItemActive } from './navigation';

describe('isNavItemActive', () => {
  it('leaves ordinary links to NavLink', () => {
    expect(isNavItemActive('guest', '/directory', '/directory', '')).toBeUndefined();
    expect(isNavItemActive('creative', '/me', '/me', '')).toBeUndefined();
    expect(isNavItemActive('council', '/council/opportunities', '/council/opportunities', '')).toBeUndefined();
  });

  it('activates coordinator workspace and follow-up tabs separately', () => {
    expect(isNavItemActive('coordinator', '/coordinator', '/coordinator', '')).toBe(true);
    expect(isNavItemActive('coordinator', '/coordinator', '/coordinator/records/r1', '')).toBe(true);
    expect(isNavItemActive('coordinator', '/coordinator', '/coordinator', '?tab=followups')).toBe(false);
    expect(isNavItemActive('coordinator', '/coordinator?tab=followups', '/coordinator', '?tab=followups')).toBe(true);
    expect(isNavItemActive('coordinator', '/coordinator?tab=followups', '/coordinator/records/r1', '?tab=followups')).toBe(false);
  });

  it('activates council overview and record-search tabs separately', () => {
    expect(isNavItemActive('council', '/council', '/council', '')).toBe(true);
    expect(isNavItemActive('council', '/council', '/council', '?tab=new')).toBe(true);
    expect(isNavItemActive('council', '/council', '/council', '?tab=records')).toBe(false);
    expect(isNavItemActive('council', '/council?tab=records', '/council', '?tab=records')).toBe(true);
    expect(isNavItemActive('council', '/council?tab=records', '/council/applications/r1', '')).toBe(false);
  });
});
