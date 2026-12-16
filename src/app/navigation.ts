import type { Role } from '../domain/types';

export function isNavItemActive(
  role: Role,
  destination: string,
  pathname: string,
  search: string,
): boolean | undefined {
  const coordinatorDestination = role === 'coordinator' && destination.startsWith('/coordinator');
  const councilQueueDestination = role === 'council' && (destination === '/council' || destination.startsWith('/council?'));
  if (!coordinatorDestination && !councilQueueDestination) return undefined;

  const tab = new URLSearchParams(search).get('tab');
  if (coordinatorDestination) {
    const followups = pathname === '/coordinator' && tab === 'followups';
    return destination.includes('tab=followups')
      ? followups
      : pathname.startsWith('/coordinator') && !followups;
  }
  return destination.includes('tab=records')
    ? pathname === '/council' && tab === 'records'
    : pathname === '/council' && tab !== 'records';
}
