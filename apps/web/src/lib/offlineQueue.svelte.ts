import {
  api,
  ApiClientError,
  type CreativeRecordDetail,
  type IntakePayload,
  type UpdateRecordPayload,
} from './api';
import {
  decryptJson,
  encryptJson,
  generateSessionKey,
  isWebCryptoAvailable,
  type EncryptedEnvelope,
} from './offlineCrypto';

export type QueueItemStatus = 'waiting' | 'sending' | 'failed' | 'conflict' | 'delivered';
export type QueueItemKind = 'new_application' | 'correction';

export interface QueueItem {
  id: string;
  localRef: string;
  idempotencyKey: string;
  kind: QueueItemKind;
  targetRecordId?: string;
  baseVersion?: number;
  payload: IntakePayload;
  status: QueueItemStatus;
  attempts: number;
  lastError?: string;
  serverSnapshot?: CreativeRecordDetail;
  deliveredRecordId?: string;
  createdAt: string;
}

const DB_NAME = 'junto-offline-queue';
const STORE_NAME = 'envelopes';
const DB_VERSION = 1;

function hasIndexedDb(): boolean {
  return typeof globalThis.indexedDB !== 'undefined';
}

function openQueueDb(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const req = globalThis.indexedDB.open(DB_NAME, DB_VERSION);
    req.onupgradeneeded = () => {
      const db = req.result;
      if (!db.objectStoreNames.contains(STORE_NAME)) {
        db.createObjectStore(STORE_NAME);
      }
    };
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error ?? new Error('IndexedDB open failed'));
  });
}

async function idbGet(key: string): Promise<EncryptedEnvelope | undefined> {
  const db = await openQueueDb();
  return new Promise((resolve, reject) => {
    const tx = db.transaction(STORE_NAME, 'readonly');
    const req = tx.objectStore(STORE_NAME).get(key);
    req.onsuccess = () => resolve(req.result as EncryptedEnvelope | undefined);
    req.onerror = () => reject(req.error ?? new Error('IndexedDB get failed'));
    tx.oncomplete = () => db.close();
  });
}

async function idbPut(key: string, value: EncryptedEnvelope): Promise<void> {
  const db = await openQueueDb();
  return new Promise((resolve, reject) => {
    const tx = db.transaction(STORE_NAME, 'readwrite');
    tx.objectStore(STORE_NAME).put(value, key);
    tx.oncomplete = () => {
      db.close();
      resolve();
    };
    tx.onerror = () => {
      db.close();
      reject(tx.error ?? new Error('IndexedDB put failed'));
    };
  });
}

async function idbClearAll(): Promise<void> {
  if (!hasIndexedDb()) return;
  const db = await openQueueDb();
  return new Promise((resolve, reject) => {
    const tx = db.transaction(STORE_NAME, 'readwrite');
    tx.objectStore(STORE_NAME).clear();
    tx.oncomplete = () => {
      db.close();
      resolve();
    };
    tx.onerror = () => {
      db.close();
      reject(tx.error ?? new Error('IndexedDB clear failed'));
    };
  });
}

function newId(): string {
  if (typeof globalThis.crypto?.randomUUID === 'function') {
    return globalThis.crypto.randomUUID();
  }
  return `q-${Date.now()}-${Math.random().toString(36).slice(2, 10)}`;
}

class OfflineQueueState {
  items = $state<QueueItem[]>([]);
  syncing = $state<boolean>(false);
  storageNotice = $state<string | null>(null);
  private activeUserId: string | null = null;
  private sessionKey: CryptoKey | null = null;
  private refCounter = 1;

  private async ensureKey(): Promise<CryptoKey | null> {
    if (!isWebCryptoAvailable()) {
      this.storageNotice =
        'Encrypted browser storage is unavailable on this device; queued items stay in memory for this session only.';
      return null;
    }
    if (!this.sessionKey) {
      this.sessionKey = await generateSessionKey();
    }
    return this.sessionKey;
  }

  private async persist(): Promise<void> {
    if (!this.activeUserId) return;
    if (!hasIndexedDb() || !isWebCryptoAvailable()) {
      this.storageNotice =
        'Encrypted offline persistence is unavailable on this browser; keep this tab open until synced.';
      return;
    }
    try {
      const key = await this.ensureKey();
      if (!key) return;
      const envelope = await encryptJson(key, this.items);
      await idbPut(this.activeUserId, envelope);
    } catch {
      this.storageNotice =
        'Could not persist encrypted queue to IndexedDB; queued items remain in memory for this session.';
    }
  }

  async load(userId: string): Promise<void> {
    if (this.activeUserId === userId && this.sessionKey) {
      return;
    }
    this.activeUserId = userId;
    this.storageNotice = null;
    if (!hasIndexedDb() || !isWebCryptoAvailable()) {
      this.storageNotice =
        'Encrypted offline persistence is unavailable on this browser; queued items remain in memory for this session.';
      return;
    }
    try {
      const key = await this.ensureKey();
      if (!key) return;
      const stored = await idbGet(userId);
      if (!stored) return;
      try {
        const decoded = await decryptJson<QueueItem[]>(key, stored);
        this.items = decoded;
        this.refCounter = decoded.length + 1;
      } catch {
        // Key is session-scoped in memory; stale ciphertext from a previous browser session cannot be decrypted.
        await idbClearAll();
      }
    } catch {
      this.storageNotice = 'Could not read offline queue storage; using in-memory queue.';
    }
  }

  async enqueue(input: {
    kind: QueueItemKind;
    payload: IntakePayload;
    targetRecordId?: string;
    baseVersion?: number;
  }): Promise<QueueItem> {
    const localRef = `DEV-${String(this.refCounter++).padStart(3, '0')}`;
    const item: QueueItem = {
      id: newId(),
      localRef,
      idempotencyKey: newId(),
      kind: input.kind,
      targetRecordId: input.targetRecordId,
      baseVersion: input.baseVersion,
      payload: input.payload,
      status: 'waiting',
      attempts: 0,
      createdAt: new Date().toISOString(),
    };
    this.items = [item, ...this.items];
    await this.persist();
    return item;
  }

  private replaceItem(updated: QueueItem) {
    this.items = this.items.map((item) => (item.id === updated.id ? updated : item));
  }

  async retryItem(id: string): Promise<void> {
    const current = this.items.find((item) => item.id === id);
    if (!current || current.status === 'delivered' || current.status === 'sending') {
      return;
    }

    const sending: QueueItem = {
      ...current,
      status: 'sending',
      attempts: current.attempts + 1,
      lastError: undefined,
    };
    this.replaceItem(sending);
    await this.persist();

    try {
      let result: CreativeRecordDetail;
      if (sending.kind === 'correction' && sending.targetRecordId) {
        const updatePayload: UpdateRecordPayload = {
          ...(sending.baseVersion !== undefined ? { baseVersion: sending.baseVersion } : {}),
          displayName: sending.payload.displayName,
          legalName: sending.payload.legalName,
          domain: sending.payload.domain,
          subsector: sending.payload.subsector,
          practice: sending.payload.practice,
          skills: sending.payload.skills,
          generalLocation: sending.payload.generalLocation,
          interests: sending.payload.interests,
          followupMode: sending.payload.followupMode,
          followupChannel: sending.payload.followupChannel,
          evidenceItems: sending.payload.evidenceItems,
          acknowledgedInfoUse: sending.payload.acknowledgedInfoUse,
          optedIn: sending.payload.optedIn,
        };
        result = await api.updateRecord(
          sending.targetRecordId,
          updatePayload,
          sending.idempotencyKey,
        );
      } else {
        result = await api.createRecord(sending.payload, sending.idempotencyKey);
      }

      this.replaceItem({
        ...sending,
        status: 'delivered',
        deliveredRecordId: result.id,
        serverSnapshot: undefined,
        lastError: undefined,
      });
    } catch (err) {
      if (err instanceof ApiClientError && err.status === 409 && err.code === 'version_conflict') {
        this.replaceItem({
          ...sending,
          status: 'conflict',
          lastError: err.message,
          serverSnapshot: err.currentRecord,
        });
      } else if (err instanceof ApiClientError) {
        this.replaceItem({
          ...sending,
          status: 'failed',
          lastError: err.message,
        });
      } else {
        this.replaceItem({
          ...sending,
          status: 'failed',
          lastError: 'Device appears offline or server could not be reached. Retry when connected.',
        });
      }
    }

    await this.persist();
  }

  async syncAll(): Promise<void> {
    if (this.syncing) return;
    this.syncing = true;
    try {
      const pendingIds = this.items
        .filter((item) => item.status === 'waiting' || item.status === 'failed')
        .map((item) => item.id);
      for (const id of pendingIds) {
        await this.retryItem(id);
      }
    } finally {
      this.syncing = false;
    }
  }

  async resolveConflictResubmit(id: string): Promise<void> {
    const current = this.items.find((item) => item.id === id);
    if (!current || !current.serverSnapshot) return;
    this.replaceItem({
      ...current,
      baseVersion: current.serverSnapshot.version,
      idempotencyKey: newId(),
      status: 'waiting',
      lastError: undefined,
      serverSnapshot: undefined,
    });
    await this.persist();
    await this.retryItem(id);
  }

  async discardItem(id: string): Promise<void> {
    this.items = this.items.filter((item) => item.id !== id);
    await this.persist();
  }

  async clearDelivered(): Promise<void> {
    this.items = this.items.filter((item) => item.status !== 'delivered');
    await this.persist();
  }

  async wipe(): Promise<void> {
    this.items = [];
    this.activeUserId = null;
    this.sessionKey = null;
    this.refCounter = 1;
    this.storageNotice = null;
    try {
      await idbClearAll();
    } catch {
      // Ignore storage wipe failures during logout.
    }
  }
}

export const offlineQueue = new OfflineQueueState();
