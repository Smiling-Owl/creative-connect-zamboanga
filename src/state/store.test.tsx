import { act, renderHook, waitFor } from '@testing-library/react';
import type { ReactNode } from 'react';
import { beforeEach, describe, expect, it } from 'vitest';
import { STORAGE_KEY, loadState } from './persistence';
import { DEMO_ORIGIN, DemoStoreProvider, demoTime, useDemo } from './store';

function wrapper({ children }: { children: ReactNode }) {
  return <DemoStoreProvider>{children}</DemoStoreProvider>;
}

describe('demo store', () => {
  beforeEach(() => {
    window.localStorage.clear();
  });

  it('formats demo timestamps deterministically', () => {
    expect(DEMO_ORIGIN).toBe('2026-10-26T09:00:00.000Z');
    expect(demoTime(0)).toBe(DEMO_ORIGIN);
    expect(demoTime(1)).toBe('2026-10-26T09:01:00.000Z');
  });

  it('starts from the baseline persona and state', () => {
    const { result } = renderHook(() => useDemo(), { wrapper });
    expect(result.current.persona.id).toBe('guest');
    expect(result.current.actor.role).toBe('guest');
    expect(result.current.state.clock).toBe(0);
    expect(result.current.notice).toBeNull();
  });

  it('runs a successful domain action with the actor and demo clock, then advances the clock', () => {
    const { result } = renderHook(() => useDemo(), { wrapper });
    let seenActor = '';
    let seenAt = '';
    act(() => {
      const outcome = result.current.run((data, ctx) => {
        seenActor = ctx.actor.role;
        seenAt = ctx.at;
        return { ok: true, data };
      });
      expect(outcome.ok).toBe(true);
    });
    expect(seenActor).toBe('guest');
    expect(seenAt).toBe(DEMO_ORIGIN);
    expect(result.current.state.clock).toBe(1);
  });

  it('does not change state or clock when a domain action fails', () => {
    const { result } = renderHook(() => useDemo(), { wrapper });
    const before = result.current.state;
    act(() => {
      const outcome = result.current.run(() => ({ ok: false, code: 'refused', message: 'Not allowed.' }));
      expect(outcome).toEqual({ ok: false, code: 'refused', message: 'Not allowed.' });
    });
    expect(result.current.state).toBe(before);
    expect(result.current.state.clock).toBe(0);
  });

  it('uses up failNextSend only after a send actually fails', () => {
    const { result } = renderHook(() => useDemo(), { wrapper });
    act(() => result.current.setFailNextSend(true));
    act(() => {
      result.current.run((data) => ({ ok: true, data, failedItemId: 'queue-1' }));
    });
    expect(result.current.state.settings.failNextSend).toBe(false);

    act(() => result.current.setFailNextSend(true));
    act(() => {
      result.current.run((data) => ({ ok: true, data }));
    });
    expect(result.current.state.settings.failNextSend).toBe(true);
  });

  it('updates persona, connection settings, access state, and intake UI independently', () => {
    const { result } = renderHook(() => useDemo(), { wrapper });
    act(() => result.current.setPersona('jun'));
    expect(result.current.actor.role).toBe('creative');
    act(() => result.current.setOnline(false));
    expect(result.current.state.settings.online).toBe(false);
    act(() => result.current.setAccess({ recovery: 'expired', returnOpportunityId: 'opp-clinic' }));
    expect(result.current.state.access).toMatchObject({ recovery: 'expired', returnOpportunityId: 'opp-clinic' });
    act(() => result.current.setIntakeUi('person-jun|new', { step: 2, optedIn: true }));
    expect(result.current.state.intakeUi['person-jun|new']).toMatchObject({ step: 2, optedIn: true });
    act(() => result.current.setIntakeUi('person-jun|new', { step: 3 }));
    expect(result.current.state.intakeUi['person-jun|new']).toMatchObject({ step: 3, optedIn: true });
  });

  it('persists committed state to this browser', async () => {
    const { result } = renderHook(() => useDemo(), { wrapper });
    act(() => {
      result.current.run((data) => ({ ok: true, data }));
    });
    await waitFor(() => expect(loadState().state.clock).toBe(1));
  });

  it('surfaces a stored-data notice and can dismiss it', () => {
    window.localStorage.setItem(STORAGE_KEY, '{oops');
    const { result } = renderHook(() => useDemo(), { wrapper });
    expect(result.current.notice).toMatch(/could not be read/);
    act(() => result.current.dismissNotice());
    expect(result.current.notice).toBeNull();
  });

  it('reset clears saved state and restores the baseline', async () => {
    const { result } = renderHook(() => useDemo(), { wrapper });
    act(() => result.current.setPersona('council'));
    act(() => result.current.setOnline(false));
    act(() => result.current.reset());
    expect(result.current.persona.id).toBe('guest');
    expect(result.current.state.settings).toEqual({ online: true, failNextSend: false });
    expect(result.current.state.clock).toBe(0);
    await waitFor(() => expect(loadState().state.personaId).toBe('guest'));
  });

  it('requires a provider', () => {
    expect(() => renderHook(() => useDemo())).toThrow('DemoStoreProvider');
  });
});
