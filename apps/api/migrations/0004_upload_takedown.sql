-- JUNTO Milestone 3A Wave 2: Audited Upload Takedown

ALTER TABLE evidence_uploads
    ADD COLUMN taken_down_at timestamptz,
    ADD COLUMN takedown_reason text,
    ADD COLUMN taken_down_by_user_id uuid REFERENCES users(id) ON DELETE SET NULL;

CREATE INDEX idx_evidence_uploads_active
    ON evidence_uploads(creative_record_id)
    WHERE taken_down_at IS NULL;
