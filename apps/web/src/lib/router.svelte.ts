import type { UserRole } from './api';

export type StaticRoutePath =
  | '/'
  | '/directory'
  | '/opportunities'
  | '/guidance'
  | '/access'
  | '/access/recover'
  | '/apply'
  | '/apply/review'
  | '/me'
  | '/me/profile'
  | '/me/referrals'
  | '/coordinator'
  | '/council'
  | '/council/admin'
  | '/council/guidance'
  | '/council/opportunities'
  | '/council/opportunities/new';

export type RouteName =
  | StaticRoutePath
  | '/directory/:id'
  | '/opportunities/:id'
  | '/coordinator/records/:id'
  | '/council/applications/:id'
  | '/council/opportunities/:id/edit'
  | '/council/referrals/:id';

export type RoutePath =
  | StaticRoutePath
  | `/directory/${string}`
  | `/opportunities/${string}`
  | `/coordinator/records/${string}`
  | `/council/applications/${string}`
  | `/council/opportunities/${string}/edit`
  | `/council/referrals/${string}`;

export interface MatchedRoute {
  name: RouteName;
  path: RoutePath;
  params: { id?: string };
}

export type AreaName = 'public' | 'creative' | 'coordinator' | 'council';

const KNOWN_STATIC_ROUTES: ReadonlySet<string> = new Set<StaticRoutePath>([
  '/',
  '/directory',
  '/opportunities',
  '/guidance',
  '/access',
  '/access/recover',
  '/apply',
  '/apply/review',
  '/me',
  '/me/profile',
  '/me/referrals',
  '/coordinator',
  '/council',
  '/council/admin',
  '/council/guidance',
  '/council/opportunities',
  '/council/opportunities/new',
]);

const SAFE_ROUTE_ID_PATTERN = /^[a-zA-Z0-9_-]{1,64}$/;

export function isSafeRouteId(raw: string): boolean {
  return SAFE_ROUTE_ID_PATTERN.test(raw);
}

function decodeSegment(segment: string): string | null {
  try {
    return decodeURIComponent(segment);
  } catch {
    return null;
  }
}

export function matchRoute(raw: string): MatchedRoute {
  const withoutQuery = raw.split(/[?#]/, 1)[0] ?? '/';
  const clean = withoutQuery.replace(/\/+$/, '') || '/';

  if (KNOWN_STATIC_ROUTES.has(clean)) {
    const path = clean as StaticRoutePath;
    return { name: path, path, params: {} };
  }

  const segments = clean.split('/').filter(Boolean);
  if (segments.length === 2) {
    const [prefix, rawId] = segments;
    const decodedId = decodeSegment(rawId);
    if (decodedId && isSafeRouteId(decodedId)) {
      if (prefix === 'directory') {
        return {
          name: '/directory/:id',
          path: `/directory/${encodeURIComponent(decodedId)}`,
          params: { id: decodedId },
        };
      }
      if (prefix === 'opportunities') {
        return {
          name: '/opportunities/:id',
          path: `/opportunities/${encodeURIComponent(decodedId)}`,
          params: { id: decodedId },
        };
      }
    }
  }

  if (segments.length === 3 && segments[0] === 'coordinator' && segments[1] === 'records') {
    const decodedId = decodeSegment(segments[2]);
    if (decodedId && isSafeRouteId(decodedId)) {
      return {
        name: '/coordinator/records/:id',
        path: `/coordinator/records/${encodeURIComponent(decodedId)}`,
        params: { id: decodedId },
      };
    }
  }

  if (segments.length === 3 && segments[0] === 'council' && segments[1] === 'applications') {
    const decodedId = decodeSegment(segments[2]);
    if (decodedId && isSafeRouteId(decodedId)) {
      return {
        name: '/council/applications/:id',
        path: `/council/applications/${encodeURIComponent(decodedId)}`,
        params: { id: decodedId },
      };
    }
  }

  if (segments.length === 3 && segments[0] === 'council' && segments[1] === 'referrals') {
    const decodedId = decodeSegment(segments[2]);
    if (decodedId && isSafeRouteId(decodedId)) {
      return {
        name: '/council/referrals/:id',
        path: `/council/referrals/${encodeURIComponent(decodedId)}`,
        params: { id: decodedId },
      };
    }
  }

  if (
    segments.length === 4 &&
    segments[0] === 'council' &&
    segments[1] === 'opportunities' &&
    segments[3] === 'edit'
  ) {
    const decodedId = decodeSegment(segments[2]);
    if (decodedId && isSafeRouteId(decodedId)) {
      return {
        name: '/council/opportunities/:id/edit',
        path: `/council/opportunities/${encodeURIComponent(decodedId)}/edit`,
        params: { id: decodedId },
      };
    }
  }

  return { name: '/', path: '/', params: {} };
}

export function normalizePath(raw: string): RoutePath {
  return matchRoute(raw).path;
}

export function canAccessRoute(role: UserRole, path: RoutePath): boolean {
  switch (matchRoute(path).name) {
    case '/':
    case '/directory':
    case '/directory/:id':
    case '/opportunities':
    case '/opportunities/:id':
    case '/guidance':
    case '/access':
    case '/access/recover':
      return true;
    case '/apply':
    case '/apply/review':
      return role === 'creative' || role === 'coordinator';
    case '/me':
    case '/me/profile':
    case '/me/referrals':
      return role === 'creative';
    case '/coordinator':
    case '/coordinator/records/:id':
      return role === 'coordinator';
    case '/council':
    case '/council/admin':
    case '/council/guidance':
    case '/council/applications/:id':
    case '/council/opportunities':
    case '/council/opportunities/new':
    case '/council/opportunities/:id/edit':
    case '/council/referrals/:id':
      return role === 'council';
  }
}

export function defaultRouteForRole(role: UserRole): StaticRoutePath {
  switch (role) {
    case 'creative':
      return '/me';
    case 'coordinator':
      return '/coordinator';
    case 'council':
      return '/council';
    case 'guest':
      return '/';
  }
}

export function areaForRole(role: UserRole): AreaName {
  return role === 'guest' ? 'public' : role;
}

export function routeTitle(path: RoutePath): string {
  switch (matchRoute(path).name) {
    case '/':
      return 'Welcome · JUNTO';
    case '/directory':
      return 'Creative directory · JUNTO';
    case '/directory/:id':
      return 'Creative profile · JUNTO';
    case '/opportunities':
      return 'Opportunities · JUNTO';
    case '/opportunities/:id':
      return 'Opportunity details · JUNTO';
    case '/guidance':
      return 'Support & guidance · JUNTO';
    case '/access':
      return 'Account access · JUNTO';
    case '/access/recover':
      return 'Access recovery · JUNTO';
    case '/apply':
      return 'Creative intake · JUNTO';
    case '/apply/review':
      return 'Review & privacy choices · JUNTO';
    case '/me':
      return 'My home · JUNTO';
    case '/me/profile':
      return 'Profile & privacy · JUNTO';
    case '/me/referrals':
      return 'My referrals · JUNTO';
    case '/coordinator':
      return 'Coordinator workspace · JUNTO';
    case '/coordinator/records/:id':
      return 'Assisted record · JUNTO';
    case '/council':
      return 'Council overview · JUNTO';
    case '/council/admin':
      return 'Sites & staff admin · JUNTO';
    case '/council/guidance':
      return 'Guidance CMS · JUNTO';
    case '/council/applications/:id':
      return 'Application review · JUNTO';
    case '/council/opportunities':
      return 'Opportunity management · JUNTO';
    case '/council/opportunities/new':
    case '/council/opportunities/:id/edit':
      return 'Opportunity editor · JUNTO';
    case '/council/referrals/:id':
      return 'Referral tracker · JUNTO';
  }
}

class RouterState {
  current = $state<RoutePath>(
    typeof window !== 'undefined' ? normalizePath(window.location.pathname) : '/',
  );
  match = $derived<MatchedRoute>(matchRoute(this.current));
  pendingOpportunityId = $state<string | null>(null);

  constructor() {
    if (typeof window !== 'undefined') {
      window.addEventListener('popstate', () => {
        this.current = normalizePath(window.location.pathname);
      });
    }
  }

  navigate(path: string) {
    const normalized = normalizePath(path);
    if (this.current === normalized) return;
    if (typeof window !== 'undefined') {
      window.history.pushState({}, '', normalized);
    }
    this.current = normalized;
  }

  setPendingOpportunity(id: string | null) {
    if (id !== null && isSafeRouteId(id)) {
      this.pendingOpportunityId = id;
    } else {
      this.pendingOpportunityId = null;
    }
  }

  clearPendingOpportunity() {
    this.pendingOpportunityId = null;
  }
}

export const router = new RouterState();
