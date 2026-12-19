import { describe, expect, it } from 'vitest';
import { projectPublicIntake, publicDirectory, publicProfileById, searchDirectory } from './publicProfile';
import { fresh } from '../test/helpers';
import type { IntakeFields } from './types';

// Strings that must never appear in any public output: contact labels, follow-up routes, notes,
// site and coordinator details, council references, and non-approved evidence.
const PRIVATE_MARKERS = [
  'Demo messaging contact',
  'coordinator_mediated',
  'channelLabel',
  'Private sample',
  'internal',
  'coord-',
  'site-',
  'CCZ-',
  'DEV-',
  'siteId',
  'personId',
  'followUp',
  'reason',
];

describe('public projection', () => {
  it('the directory returns only listed records', () => {
    const names = publicDirectory(fresh()).map((p) => p.id).sort();
    expect(names).toEqual(['rec-dani', 'rec-noel', 'rec-rhea', 'rec-vina']);
  });

  it('filters by an exact public skill', () => {
    expect(searchDirectory(fresh(), { skill: 'Poster layout' }).map((profile) => profile.id)).toEqual(['rec-rhea']);
  });

  it('filters by public creative domain while preserving the specific practice filter', () => {
    expect(searchDirectory(fresh(), { domain: 'Visual Arts' }).map((profile) => profile.id)).toEqual(['rec-dani']);
    expect(searchDirectory(fresh(), { practice: 'Watercolor' })).toEqual([]);
  });

  it('filters by public creative sub-sector and searches across it', () => {
    expect(searchDirectory(fresh(), { subsector: 'Drawing' }).map((profile) => profile.id)).toEqual(['rec-dani']);
    expect(searchDirectory(fresh(), { query: 'gastronomy' })).toEqual([]);
    expect(searchDirectory(fresh(), { query: 'arts and crafts' }).map((profile) => profile.id)).toEqual(['rec-vina']);
  });

  it('previews only display fields and explicitly approved evidence from an intake draft', () => {
    const fields = fresh().drafts.find((draft) => draft.id === 'draft-jun')!.fields;
    const preview = projectPublicIntake('draft-preview', {
      ...fields,
      domain: 'Design',
      subsector: 'Graphic and image design',
      displayName: 'Preview name (demo)',
      evidence: [
        { id: 'ok', kind: 'sample', text: 'Public sample (fictional)', publicApproved: true },
        { id: 'private', kind: 'sample', text: 'Private sample (fictional)', publicApproved: false },
      ],
    } as IntakeFields, '2026-10-26T09:00:00.000Z');
    expect(preview).toEqual({
      id: 'draft-preview',
      displayName: 'Preview name (demo)',
      domain: 'Design',
      subsector: 'Graphic and image design',
      practice: fields.practice,
      skills: fields.skills,
      area: fields.area,
      evidence: [{ kind: 'sample', text: 'Public sample (fictional)' }],
      lastUpdated: '2026-10-26T09:00:00.000Z',
    });
    expect(JSON.stringify(preview)).not.toContain('Jun (fictional)');
    expect(JSON.stringify(preview)).not.toContain('Private sample');
  });

  it('a private verified record is not reachable by id', () => {
    expect(publicProfileById(fresh(), 'rec-joel')).toBeNull();
  });

  it('an unknown id looks the same as a private one', () => {
    expect(publicProfileById(fresh(), 'rec-does-not-exist')).toBeNull();
  });

  it('no public profile contains private fields, notes, references, or non-approved evidence', () => {
    const data = fresh();
    for (const profile of publicDirectory(data)) {
      const text = JSON.stringify(profile);
      for (const marker of PRIVATE_MARKERS) {
        expect(text, `profile ${profile.id} leaks "${marker}"`).not.toContain(marker);
      }
      expect(Object.keys(profile).sort()).toEqual(['area', 'displayName', 'domain', 'evidence', 'id', 'lastUpdated', 'practice', 'skills', 'subsector']);
    }
  });

  it('public evidence includes only items the creator approved, even on a listed record with private items', () => {
    const data = fresh();
    const withPrivate = {
      ...data,
      records: data.records.map((r) =>
        r.id === 'rec-dani'
          ? { ...r, intake: { ...r.intake, evidence: [...r.intake.evidence, { id: 'ev-private', kind: 'sample' as const, text: 'Private contact sheet (fictional)', publicApproved: false }] } }
          : r,
      ),
    };
    const profile = publicProfileById(withPrivate, 'rec-dani')!;
    expect(profile).not.toBeNull();
    expect(profile.evidence.map((e) => e.text)).not.toContain('Private contact sheet (fictional)');
    expect(profile.evidence.length).toBe(withPrivate.records.find((r) => r.id === 'rec-dani')!.intake.evidence.filter((e) => e.publicApproved).length);
  });
});
