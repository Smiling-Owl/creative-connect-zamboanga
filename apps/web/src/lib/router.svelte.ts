import type { UserRole } from './api';

export type RoutePath =
  | '/'
  | '/directory'
  | '/opportunities'
  | '/guidance'
  | '/access'
  | '/access/recover'
  | '/me'
  | '/coordinator'
  | '/council';

export type AreaName = 'public' | 'creative' | 'coordinator' | 'council';

const KNOWN_ROUTES: ReadonlySet<string> = new Set<RoutePath>([
  '/',
  '/directory',
  '/opportunities',
  '/guidance',
  '/access',
  '/access/recover',
  '/me',
  '/coordinator',
  '/council',
]);

export function normalizePath(raw: string): RoutePath {
  const clean = raw.replace(/\/+$/, '') || '/';
  if (KNOWN_ROUTES.has(clean)) {
    return clean as RoutePath;
  }
  return '/';
}

export function canAccessRoute(role: UserRole, path: RoutePath): boolean {
  switch (path) {
    case '/':
    case '/directory':
    case '/opportunities':
    case '/guidance':
    case '/access':
    case '/access/recover':
      return true;
    case '/me':
      return role === 'creative';
    case '/coordinator':
      return role === 'coordinator';
    case '/council':
      return role === 'council';
  }
}

export function defaultRouteForRole(role: UserRole): RoutePath {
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
  switch (path) {
    case '/':
      return 'Welcome · JUNTO';
    case '/directory':
      return 'Creative directory · JUNTO';
    case '/opportunities':
      return 'Opportunities · JUNTO';
    case '/guidance':
      return 'Support & guidance · JUNTO';
    case '/access':
      return 'Account access · JUNTO';
    case '/access/recover':
      return 'Access recovery · JUNTO';
    case '/me':
      return 'My home · JUNTO';
    case '/coordinator':
      return 'Coordinator workspace · JUNTO';
    case '/council':
      return 'Council overview · JUNTO';
  }
}

class RouterState {
  current = $state<RoutePath>(
    typeof window !== 'undefined' ? normalizePath(window.location.pathname) : '/',
  );

  constructor() {
    if (typeof window !== 'undefined') {
      window.addEventListener('popstate', () => {
        this.current = normalizePath(window.location.pathname);
      });
    }
  }

  navigate(path: RoutePath) {
    if (this.current === path) return;
    if (typeof window !== 'undefined') {
      window.history.pushState({}, '', path);
    }
    this.current = path;
  }
}

export const router = new RouterState();
