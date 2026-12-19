export type RoutePath = '/' | '/directory' | '/opportunities' | '/guidance' | '/access';

function normalizePath(raw: string): RoutePath {
  const clean = raw.replace(/\/+$/, '') || '/';
  if (
    clean === '/' ||
    clean === '/directory' ||
    clean === '/opportunities' ||
    clean === '/guidance' ||
    clean === '/access'
  ) {
    return clean;
  }
  return '/';
}

class RouterState {
  current = $state<RoutePath>(normalizePath(window.location.pathname));

  constructor() {
    window.addEventListener('popstate', () => {
      this.current = normalizePath(window.location.pathname);
    });
  }

  navigate(path: RoutePath) {
    if (this.current === path) return;
    window.history.pushState({}, '', path);
    this.current = path;
  }
}

export const router = new RouterState();
