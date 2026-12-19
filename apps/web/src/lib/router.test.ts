import { describe, expect, it } from 'vitest';
import type { UserRole } from './api';
import {
  areaForRole,
  canAccessRoute,
  defaultRouteForRole,
  normalizePath,
  routeTitle,
  type RoutePath,
} from './router.svelte';

const publicRoutes: RoutePath[] = [
  '/',
  '/directory',
  '/opportunities',
  '/guidance',
  '/access',
  '/access/recover',
];

const allRoles: UserRole[] = ['guest', 'creative', 'coordinator', 'council'];

describe('router helpers', () => {
  it('normalizes known routes, trims trailing slashes, and falls back to /', () => {
    expect(normalizePath('/')).toBe('/');
    expect(normalizePath('/directory/')).toBe('/directory');
    expect(normalizePath('/access/recover/')).toBe('/access/recover');
    expect(normalizePath('/me')).toBe('/me');
    expect(normalizePath('/coordinator')).toBe('/coordinator');
    expect(normalizePath('/council')).toBe('/council');
    expect(normalizePath('/unknown-route')).toBe('/');
  });

  it('allows every role to access public and account-access routes', () => {
    for (const role of allRoles) {
      for (const path of publicRoutes) {
        expect(canAccessRoute(role, path)).toBe(true);
      }
    }
  });

  it('enforces role boundaries on /me, /coordinator, and /council', () => {
    expect(canAccessRoute('guest', '/me')).toBe(false);
    expect(canAccessRoute('guest', '/coordinator')).toBe(false);
    expect(canAccessRoute('guest', '/council')).toBe(false);

    expect(canAccessRoute('creative', '/me')).toBe(true);
    expect(canAccessRoute('creative', '/coordinator')).toBe(false);
    expect(canAccessRoute('creative', '/council')).toBe(false);

    expect(canAccessRoute('coordinator', '/me')).toBe(false);
    expect(canAccessRoute('coordinator', '/coordinator')).toBe(true);
    expect(canAccessRoute('coordinator', '/council')).toBe(false);

    expect(canAccessRoute('council', '/me')).toBe(false);
    expect(canAccessRoute('council', '/coordinator')).toBe(false);
    expect(canAccessRoute('council', '/council')).toBe(true);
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

  it('provides descriptive document titles for every route', () => {
    expect(routeTitle('/access')).toContain('Account access');
    expect(routeTitle('/access/recover')).toContain('Access recovery');
    expect(routeTitle('/council')).toContain('Council overview');
  });
});
