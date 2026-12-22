import { describe, expect, it } from 'vitest';
import type { UserRole } from './api';
import {
  areaForRole,
  canAccessRoute,
  defaultRouteForRole,
  isSafeRouteId,
  matchRoute,
  normalizePath,
  router,
  routeTitle,
  type RoutePath,
} from './router.svelte';

const publicRoutes: RoutePath[] = [
  '/',
  '/directory',
  '/directory/00000000-0000-0000-0000-000000000001',
  '/opportunities',
  '/opportunities/00000000-0000-0000-0000-000000000002',
  '/guidance',
  '/access',
  '/access/recover',
];

const allRoles: UserRole[] = ['guest', 'creative', 'coordinator', 'council'];

describe('router helpers', () => {
  it('normalizes known static and dynamic routes, trims trailing slashes, and falls back to /', () => {
    expect(normalizePath('/')).toBe('/');
    expect(normalizePath('/directory/')).toBe('/directory');
    expect(normalizePath('/access/recover/')).toBe('/access/recover');
    expect(normalizePath('/me')).toBe('/me');
    expect(normalizePath('/coordinator')).toBe('/coordinator');
    expect(normalizePath('/council')).toBe('/council');
    expect(normalizePath('/directory/abc-123/')).toBe('/directory/abc-123');
    expect(normalizePath('/opportunities/opp_42')).toBe('/opportunities/opp_42');
    expect(normalizePath('/unknown-route')).toBe('/');
  });

  it('parses dynamic /directory/:id and /opportunities/:id routes and rejects unsafe IDs', () => {
    const profileMatch = matchRoute('/directory/00000000-0000-0000-0000-000000000001');
    expect(profileMatch).toEqual({
      name: '/directory/:id',
      path: '/directory/00000000-0000-0000-0000-000000000001',
      params: { id: '00000000-0000-0000-0000-000000000001' },
    });

    const oppMatch = matchRoute('/opportunities/opp-2026-01?ref=share');
    expect(oppMatch).toEqual({
      name: '/opportunities/:id',
      path: '/opportunities/opp-2026-01',
      params: { id: 'opp-2026-01' },
    });

    expect(matchRoute('/directory/bad/extra/segment')).toEqual({
      name: '/',
      path: '/',
      params: {},
    });
    expect(matchRoute('/opportunities/https%3A%2F%2Fevil.example')).toEqual({
      name: '/',
      path: '/',
      params: {},
    });

    expect(matchRoute('/coordinator/records/00000000-0000-0000-0000-000000000003')).toEqual({
      name: '/coordinator/records/:id',
      path: '/coordinator/records/00000000-0000-0000-0000-000000000003',
      params: { id: '00000000-0000-0000-0000-000000000003' },
    });

    expect(matchRoute('/council/applications/00000000-0000-0000-0000-000000000004')).toEqual({
      name: '/council/applications/:id',
      path: '/council/applications/00000000-0000-0000-0000-000000000004',
      params: { id: '00000000-0000-0000-0000-000000000004' },
    });

    expect(matchRoute('/council/opportunities/opp-1/edit')).toEqual({
      name: '/council/opportunities/:id/edit',
      path: '/council/opportunities/opp-1/edit',
      params: { id: 'opp-1' },
    });

    expect(matchRoute('/council/referrals/opp-1')).toEqual({
      name: '/council/referrals/:id',
      path: '/council/referrals/opp-1',
      params: { id: 'opp-1' },
    });
  });

  it('bounds pendingOpportunityId to safe IDs and rejects arbitrary URLs', () => {
    expect(isSafeRouteId('00000000-0000-0000-0000-000000000002')).toBe(true);
    expect(isSafeRouteId('https://evil.example/phish')).toBe(false);
    expect(isSafeRouteId('../council')).toBe(false);

    router.setPendingOpportunity('00000000-0000-0000-0000-000000000002');
    expect(router.pendingOpportunityId).toBe('00000000-0000-0000-0000-000000000002');

    router.setPendingOpportunity('https://evil.example/redirect');
    expect(router.pendingOpportunityId).toBeNull();

    router.setPendingOpportunity('opp-123');
    expect(router.pendingOpportunityId).toBe('opp-123');
    router.clearPendingOpportunity();
    expect(router.pendingOpportunityId).toBeNull();
  });

  it('allows every role to access public, detail, and account-access routes', () => {
    for (const role of allRoles) {
      for (const path of publicRoutes) {
        expect(canAccessRoute(role, path)).toBe(true);
      }
    }
  });

  it('enforces role boundaries on /apply, /apply/review, /me, /me/profile, /coordinator, and /council', () => {
    expect(canAccessRoute('guest', '/apply')).toBe(false);
    expect(canAccessRoute('guest', '/apply/review')).toBe(false);
    expect(canAccessRoute('guest', '/me')).toBe(false);
    expect(canAccessRoute('guest', '/me/profile')).toBe(false);
    expect(canAccessRoute('guest', '/coordinator')).toBe(false);
    expect(canAccessRoute('guest', '/council')).toBe(false);

    expect(canAccessRoute('creative', '/apply')).toBe(true);
    expect(canAccessRoute('creative', '/apply/review')).toBe(true);
    expect(canAccessRoute('creative', '/me')).toBe(true);
    expect(canAccessRoute('creative', '/me/profile')).toBe(true);
    expect(canAccessRoute('creative', '/coordinator')).toBe(false);
    expect(canAccessRoute('creative', '/council')).toBe(false);

    expect(canAccessRoute('coordinator', '/apply')).toBe(true);
    expect(canAccessRoute('coordinator', '/apply/review')).toBe(true);
    expect(canAccessRoute('coordinator', '/me')).toBe(false);
    expect(canAccessRoute('coordinator', '/me/profile')).toBe(false);
    expect(canAccessRoute('coordinator', '/coordinator')).toBe(true);
    expect(canAccessRoute('coordinator', '/coordinator/records/rec-1')).toBe(true);
    expect(canAccessRoute('coordinator', '/council')).toBe(false);

    expect(canAccessRoute('creative', '/coordinator/records/rec-1')).toBe(false);
    expect(canAccessRoute('council', '/coordinator/records/rec-1')).toBe(false);
    expect(canAccessRoute('guest', '/coordinator/records/rec-1')).toBe(false);

    expect(canAccessRoute('council', '/apply')).toBe(false);
    expect(canAccessRoute('council', '/apply/review')).toBe(false);
    expect(canAccessRoute('council', '/me')).toBe(false);
    expect(canAccessRoute('council', '/me/profile')).toBe(false);
    expect(canAccessRoute('council', '/coordinator')).toBe(false);
    expect(canAccessRoute('council', '/council')).toBe(true);
    expect(canAccessRoute('council', '/council/admin')).toBe(true);
    expect(canAccessRoute('council', '/council/guidance')).toBe(true);
    expect(canAccessRoute('council', '/council/applications/rec-1')).toBe(true);
    expect(canAccessRoute('council', '/council/opportunities')).toBe(true);
    expect(canAccessRoute('council', '/council/opportunities/new')).toBe(true);
    expect(canAccessRoute('council', '/council/opportunities/opp-1/edit')).toBe(true);
    expect(canAccessRoute('council', '/council/referrals/opp-1')).toBe(true);
    expect(canAccessRoute('council', '/me/referrals')).toBe(false);

    expect(canAccessRoute('creative', '/me/referrals')).toBe(true);
    expect(canAccessRoute('creative', '/council/admin')).toBe(false);
    expect(canAccessRoute('creative', '/council/guidance')).toBe(false);
    expect(canAccessRoute('creative', '/council/opportunities')).toBe(false);
    expect(canAccessRoute('creative', '/council/referrals/opp-1')).toBe(false);

    expect(canAccessRoute('coordinator', '/council/admin')).toBe(false);
    expect(canAccessRoute('coordinator', '/council/guidance')).toBe(false);
    expect(canAccessRoute('coordinator', '/council/applications/rec-1')).toBe(false);
    expect(canAccessRoute('coordinator', '/council/opportunities')).toBe(false);
    expect(canAccessRoute('coordinator', '/me/referrals')).toBe(false);

    expect(canAccessRoute('creative', '/council/applications/rec-1')).toBe(false);
    expect(canAccessRoute('guest', '/council/admin')).toBe(false);
    expect(canAccessRoute('guest', '/council/guidance')).toBe(false);
    expect(canAccessRoute('guest', '/council/applications/rec-1')).toBe(false);
    expect(canAccessRoute('guest', '/me/referrals')).toBe(false);
  });

  it('maps roles to default workspace routes and Vinta data-area tokens', () => {
    expect(defaultRouteForRole('guest')).toBe('/');
    expect(defaultRouteForRole('creative')).toBe('/me');
    expect(defaultRouteForRole('coordinator')).toBe('/coordinator');
    expect(defaultRouteForRole('council')).toBe('/council');

    expect(areaForRole('guest')).toBe('public');
    expect(areaForRole('creative')).toBe('creative');
    expect(areaForRole('coordinator')).toBe('coordinator');
    expect(areaForRole('council')).toBe('council');
  });

  it('provides descriptive document titles for static and dynamic routes', () => {
    expect(routeTitle('/access')).toContain('Account access');
    expect(routeTitle('/access/recover')).toContain('Access recovery');
    expect(routeTitle('/council')).toContain('Council overview');
    expect(routeTitle('/directory/prof-1')).toContain('Creative profile');
    expect(routeTitle('/opportunities/opp-1')).toContain('Opportunity details');
  });
});
