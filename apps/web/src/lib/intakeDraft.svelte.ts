import type {
  CreativeRecordDetail,
  EvidenceItem,
  EvidenceKind,
  FollowupMode,
  IntakePayload,
  PublicCreativeProfile,
  UpdateRecordPayload,
  UserRole,
} from './api';

export type IntakeStep = 1 | 2 | 3;

export interface IntakeFieldError {
  fieldId: string;
  message: string;
}

export interface IntakeDraftData {
  step: IntakeStep;
  displayName: string;
  legalName: string;
  domain: string;
  subsector: string;
  practice: string;
  skillsText: string;
  generalLocation: string;
  interestsText: string;
  followupMode: FollowupMode;
  followupChannel: string;
  evidenceItems: EvidenceItem[];
  optedIn: boolean;
  acknowledgedInfoUse: boolean;
  editingRecordId: string | null;
  editingVersion: number | null;
}

export function parseCommaList(raw: string): string[] {
  const seen = new Set<string>();
  const out: string[] = [];
  for (const part of raw.split(/[,\n]/)) {
    const trimmed = part.trim();
    if (!trimmed) continue;
    const key = trimmed.toLowerCase();
    if (seen.has(key)) continue;
    seen.add(key);
    out.push(trimmed);
  }
  return out;
}

export function createEmptyEvidence(index: number): EvidenceItem {
  return {
    id: `ev-${index}`,
    kind: 'sample',
    label: '',
    summary: '',
    approvedForPublic: false,
  };
}

export function createDefaultDraft(): IntakeDraftData {
  return {
    step: 1,
    displayName: '',
    legalName: '',
    domain: '',
    subsector: '',
    practice: '',
    skillsText: '',
    generalLocation: '',
    interestsText: '',
    followupMode: 'own_channel',
    followupChannel: '',
    evidenceItems: [createEmptyEvidence(1)],
    optedIn: false,
    acknowledgedInfoUse: false,
    editingRecordId: null,
    editingVersion: null,
  };
}

/**
 * Pure allow-listed public preview projection for R02 and C02.
 * Never exposes legalName, followupChannel, followupMode, internalNotes, or unapproved evidence.
 */
export function projectDraftPreview(draft: IntakeDraftData): PublicCreativeProfile {
  return {
    id: draft.editingRecordId ?? 'draft-preview',
    displayName: draft.displayName.trim() || 'Display name not entered yet',
    domain: draft.domain.trim() || 'Domain not selected yet',
    subsector: draft.subsector.trim() || 'Sub-sector not selected yet',
    practice: draft.practice.trim() || 'Specific practice not entered yet',
    skills: parseCommaList(draft.skillsText),
    generalLocation: draft.generalLocation.trim() || 'General location not entered yet',
    evidence: draft.evidenceItems
      .filter(
        (item) =>
          item.approvedForPublic &&
          item.label.trim().length > 0 &&
          item.summary.trim().length > 0,
      )
      .map((item) => ({
        id: item.id,
        kind: item.kind,
        label: item.label.trim(),
        summary: item.summary.trim(),
      })),
    updatedAt: new Date().toISOString(),
    councilInquiryRoute: 'Council-mediated inquiry (contact details are never published)',
  };
}

export function projectRecordPreview(record: CreativeRecordDetail): PublicCreativeProfile {
  return {
    id: record.id,
    displayName: record.displayName,
    domain: record.domain,
    subsector: record.subsector,
    practice: record.practice,
    skills: record.skills,
    generalLocation: record.generalLocation,
    evidence: record.evidenceItems
      .filter((item) => item.approvedForPublic)
      .map((item) => ({
        id: item.id,
        kind: item.kind,
        label: item.label,
        summary: item.summary,
      })),
    updatedAt: record.updatedAt,
    councilInquiryRoute: 'Council-mediated inquiry (contact details are never published)',
  };
}

const VALID_EVIDENCE_KINDS: ReadonlySet<EvidenceKind> = new Set<EvidenceKind>([
  'link',
  'sample',
  'assisted_description',
]);

export function validateIntakeStep(
  step: IntakeStep,
  draft: IntakeDraftData,
  role: UserRole,
): IntakeFieldError[] {
  const errors: IntakeFieldError[] = [];

  if (step === 1) {
    if (!draft.displayName.trim()) {
      errors.push({ fieldId: 'intake-display-name', message: 'Enter your display name.' });
    }
    if (!draft.legalName.trim()) {
      errors.push({
        fieldId: 'intake-legal-name',
        message: 'Enter your full name for the private council record.',
      });
    }
    if (draft.followupMode === 'coordinator_mediated' && role !== 'coordinator') {
      errors.push({
        fieldId: 'intake-followup-mode',
        message: 'Coordinator-mediated follow-up is only available for assisted intake.',
      });
    }
    if (draft.followupMode === 'own_channel' && !draft.followupChannel.trim()) {
      errors.push({
        fieldId: 'intake-followup-channel',
        message: 'Enter how the council can follow up with you (email, phone, or hub desk).',
      });
    }
  }

  if (step === 2) {
    if (!draft.domain.trim()) {
      errors.push({ fieldId: 'intake-domain', message: 'Choose a creative domain.' });
    }
    if (!draft.subsector.trim()) {
      errors.push({ fieldId: 'intake-subsector', message: 'Choose a creative sub-sector.' });
    }
    if (!draft.practice.trim()) {
      errors.push({
        fieldId: 'intake-practice',
        message: 'Describe your specific creative practice.',
      });
    }
    if (parseCommaList(draft.skillsText).length === 0) {
      errors.push({
        fieldId: 'intake-skills',
        message: 'Enter at least one skill (separate multiple skills with commas).',
      });
    }
    if (!draft.generalLocation.trim()) {
      errors.push({
        fieldId: 'intake-location',
        message: 'Enter your barangay, district, or general location.',
      });
    }
  }

  if (step === 3) {
    const cleaned = draft.evidenceItems.filter(
      (item) => item.label.trim().length > 0 || item.summary.trim().length > 0,
    );
    if (cleaned.length === 0) {
      errors.push({
        fieldId: 'evidence-label-0',
        message: 'Add at least one work sample, link, or coordinator description.',
      });
    } else {
      draft.evidenceItems.forEach((item, idx) => {
        const hasAny = item.label.trim().length > 0 || item.summary.trim().length > 0;
        if (!hasAny) return;
        if (!VALID_EVIDENCE_KINDS.has(item.kind)) {
          errors.push({
            fieldId: `evidence-kind-${idx}`,
            message: `Choose a valid evidence type for item ${idx + 1}.`,
          });
        }
        if (!item.label.trim()) {
          errors.push({
            fieldId: `evidence-label-${idx}`,
            message: `Enter a short title for work sample ${idx + 1}.`,
          });
        }
        if (!item.summary.trim()) {
          errors.push({
            fieldId: `evidence-summary-${idx}`,
            message: `Enter a brief description for work sample ${idx + 1}.`,
          });
        }
      });
    }
  }

  return errors;
}

export function validateFullDraft(
  draft: IntakeDraftData,
  role: UserRole,
): IntakeFieldError[] {
  return [
    ...validateIntakeStep(1, draft, role),
    ...validateIntakeStep(2, draft, role),
    ...validateIntakeStep(3, draft, role),
  ];
}

class IntakeDraftStore {
  data = $state<IntakeDraftData>(createDefaultDraft());
  private nextEvidenceCounter = 2;

  setStep(step: IntakeStep) {
    this.data.step = step;
  }

  addEvidence() {
    this.data.evidenceItems = [
      ...this.data.evidenceItems,
      createEmptyEvidence(this.nextEvidenceCounter++),
    ];
  }

  removeEvidence(id: string) {
    if (this.data.evidenceItems.length <= 1) return;
    this.data.evidenceItems = this.data.evidenceItems.filter((item) => item.id !== id);
  }

  reset() {
    this.data = createDefaultDraft();
    this.nextEvidenceCounter = 2;
  }

  loadFromRecord(record: CreativeRecordDetail) {
    this.data = {
      step: 1,
      displayName: record.displayName,
      legalName: record.legalName,
      domain: record.domain,
      subsector: record.subsector,
      practice: record.practice,
      skillsText: record.skills.join(', '),
      generalLocation: record.generalLocation,
      interestsText: record.interests.join(', '),
      followupMode: record.followupMode,
      followupChannel: record.followupChannel ?? '',
      evidenceItems:
        record.evidenceItems.length > 0
          ? record.evidenceItems.map((item) => ({ ...item }))
          : [createEmptyEvidence(1)],
      optedIn: record.optedIn,
      acknowledgedInfoUse: record.acknowledgedInfoUse,
      editingRecordId: record.id,
      editingVersion: record.version,
    };
    this.nextEvidenceCounter = this.data.evidenceItems.length + 1;
  }

  private cleanedEvidence(): EvidenceItem[] {
    return this.data.evidenceItems
      .filter((item) => item.label.trim().length > 0 && item.summary.trim().length > 0)
      .map((item) => ({
        id: item.id,
        kind: item.kind,
        label: item.label.trim(),
        summary: item.summary.trim(),
        approvedForPublic: item.approvedForPublic,
      }));
  }

  toIntakePayload(): IntakePayload {
    return {
      displayName: this.data.displayName.trim(),
      legalName: this.data.legalName.trim(),
      domain: this.data.domain.trim(),
      subsector: this.data.subsector.trim(),
      practice: this.data.practice.trim(),
      skills: parseCommaList(this.data.skillsText),
      generalLocation: this.data.generalLocation.trim(),
      interests: parseCommaList(this.data.interestsText),
      followupMode: this.data.followupMode,
      followupChannel:
        this.data.followupMode === 'own_channel' ? this.data.followupChannel.trim() : null,
      evidenceItems: this.cleanedEvidence(),
      acknowledgedInfoUse: this.data.acknowledgedInfoUse,
      optedIn: this.data.optedIn,
    };
  }

  toUpdatePayload(): UpdateRecordPayload {
    return {
      ...(this.data.editingVersion !== null ? { baseVersion: this.data.editingVersion } : {}),
      displayName: this.data.displayName.trim(),
      legalName: this.data.legalName.trim(),
      domain: this.data.domain.trim(),
      subsector: this.data.subsector.trim(),
      practice: this.data.practice.trim(),
      skills: parseCommaList(this.data.skillsText),
      generalLocation: this.data.generalLocation.trim(),
      interests: parseCommaList(this.data.interestsText),
      followupMode: this.data.followupMode,
      followupChannel:
        this.data.followupMode === 'own_channel' ? this.data.followupChannel.trim() : null,
      evidenceItems: this.cleanedEvidence(),
      acknowledgedInfoUse: this.data.acknowledgedInfoUse,
      optedIn: this.data.optedIn,
    };
  }
}

export const intakeDraft = new IntakeDraftStore();
