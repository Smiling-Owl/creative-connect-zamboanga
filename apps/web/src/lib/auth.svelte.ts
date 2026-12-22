import {
  api,
  type AuthUser,
  type ClaimAccountPayload,
  type LoginPayload,
  type SignupPayload,
  type UserRole,
} from './api';
import { offlineQueue } from './offlineQueue.svelte';

class AuthState {
  user = $state<AuthUser | null>(null);
  loading = $state<boolean>(false);
  initialized = $state<boolean>(false);
  role = $derived<UserRole>(this.user?.role ?? 'guest');

  async refresh(): Promise<AuthUser | null> {
    this.loading = true;
    try {
      const current = await api.me();
      this.user = current;
      return current;
    } catch {
      this.user = null;
      return null;
    } finally {
      this.initialized = true;
      this.loading = false;
    }
  }

  async login(payload: LoginPayload): Promise<AuthUser> {
    this.loading = true;
    try {
      const signedIn = await api.login(payload);
      this.user = signedIn;
      this.initialized = true;
      return signedIn;
    } finally {
      this.loading = false;
    }
  }

  async signup(payload: SignupPayload): Promise<AuthUser> {
    this.loading = true;
    try {
      const created = await api.signup(payload);
      this.user = created;
      this.initialized = true;
      return created;
    } finally {
      this.loading = false;
    }
  }

  async logout(): Promise<void> {
    this.loading = true;
    try {
      await api.logout();
    } finally {
      this.user = null;
      await offlineQueue.wipe();
      this.loading = false;
    }
  }

  async claim(payload: ClaimAccountPayload): Promise<AuthUser> {
    this.loading = true;
    try {
      const claimed = await api.claimAccount(payload);
      this.user = claimed;
      this.initialized = true;
      return claimed;
    } finally {
      this.loading = false;
    }
  }

  async acceptStaffInvite(payload: { token: string; password: string }): Promise<AuthUser> {
    this.loading = true;
    try {
      const accepted = await api.acceptStaffInvite(payload);
      this.user = accepted;
      this.initialized = true;
      return accepted;
    } finally {
      this.loading = false;
    }
  }
}

export const auth = new AuthState();
