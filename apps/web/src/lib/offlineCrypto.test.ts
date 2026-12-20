import { describe, expect, it } from 'vitest';
import {
  decryptJson,
  encryptJson,
  generateSessionKey,
  isWebCryptoAvailable,
} from './offlineCrypto';

describe('offlineCrypto (AES-GCM)', () => {
  it('round-trips JSON payloads without exposing plaintext PII in ciphertext', async () => {
    expect(isWebCryptoAvailable()).toBe(true);

    const key = await generateSessionKey();
    const secretPayload = {
      localRef: 'DEV-001',
      legalName: 'Mikaela Sensitive Legal Name',
      followupChannel: 'private-contact-0917@demo.invalid',
    };

    const envelope = await encryptJson(key, secretPayload);
    expect(envelope.version).toBe(1);
    expect(envelope.iv.length).toBeGreaterThan(0);
    expect(envelope.ciphertext.length).toBeGreaterThan(0);
    expect(envelope.ciphertext).not.toContain('Mikaela');
    expect(envelope.ciphertext).not.toContain('private-contact-0917');

    const decoded = await decryptJson<typeof secretPayload>(key, envelope);
    expect(decoded).toEqual(secretPayload);
  });

  it('rejects decryption with a different session key', async () => {
    const keyA = await generateSessionKey();
    const keyB = await generateSessionKey();

    const envelope = await encryptJson(keyA, { note: 'confidential' });
    await expect(decryptJson(keyB, envelope)).rejects.toThrow();
  });
});
