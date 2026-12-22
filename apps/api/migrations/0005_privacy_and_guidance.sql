-- JUNTO Milestone 3C: RA 10173 DSAR Export, Withdrawal Anonymization, & Council Guidance CMS

ALTER TABLE creative_records
    ADD COLUMN anonymized_at timestamptz;

DO $$
DECLARE
    constraint_name text;
BEGIN
    SELECT conname
    INTO constraint_name
    FROM pg_constraint
    WHERE conrelid = 'creative_records'::regclass
      AND contype = 'c'
      AND pg_get_constraintdef(oid) LIKE '%followup_mode%'
      AND pg_get_constraintdef(oid) LIKE '%followup_channel%';

    IF constraint_name IS NOT NULL THEN
        EXECUTE format('ALTER TABLE creative_records DROP CONSTRAINT %I', constraint_name);
    END IF;
END $$;

ALTER TABLE creative_records
    ADD CONSTRAINT creative_records_followup_check CHECK (
        anonymized_at IS NOT NULL
        OR (
            followup_mode = 'own_channel'
            AND followup_channel IS NOT NULL
            AND length(btrim(followup_channel)) > 0
        )
        OR (
            followup_mode = 'coordinator_mediated'
            AND followup_coordinator_id IS NOT NULL
        )
    );

ALTER TABLE audit_events
    DROP CONSTRAINT IF EXISTS audit_events_entity_type_check;

ALTER TABLE audit_events
    ADD CONSTRAINT audit_events_entity_type_check CHECK (
        entity_type IN (
            'creative_record',
            'opportunity',
            'referral',
            'case',
            'account',
            'session',
            'guidance'
        )
    );

CREATE TABLE guidance_items (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    slug text NOT NULL UNIQUE,
    topic text NOT NULL CHECK (topic IN ('formalization', 'ip', 'support')),
    title text NOT NULL,
    summary text NOT NULL,
    points jsonb NOT NULL DEFAULT '[]'::jsonb,
    source_label text NOT NULL,
    last_reviewed text NOT NULL,
    next_step_label text,
    next_step_path text,
    sort_order integer NOT NULL DEFAULT 100,
    is_published boolean NOT NULL DEFAULT true,
    updated_by_user_id uuid REFERENCES users(id) ON DELETE SET NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX idx_guidance_items_published
    ON guidance_items(sort_order, created_at)
    WHERE is_published = true;

INSERT INTO guidance_items (
    slug, topic, title, summary, points, source_label, last_reviewed,
    next_step_label, next_step_path, sort_order, is_published
)
VALUES
    (
        'guide-council-registration',
        'formalization',
        'Registering with the council',
        'Registering records your creative practice so the council can consider you for support, activities, and referrals. It is separate from business registration and taxes.',
        '["You can register on your own or with a coordinator at a fictional demo site.","A polished portfolio website, business permit, or government ID is not required for this prototype.","Verification confirms council membership checks; it is not a quality rating or a promise of work."]'::jsonb,
        'Example source — to be confirmed by the council',
        '2026-12-20',
        'Start or continue registration',
        '/access?mode=signup',
        10,
        true
    ),
    (
        'guide-business-permits',
        'formalization',
        'Business permits come from the issuing office',
        'Business permits, clearances, and tax registrations are handled by the office that issues them, not by this council service. Requirements depend on the type and location of your practice.',
        '["Ask the issuing office to confirm the current requirements, fees, and deadlines for your situation.","Keep dated copies of applications, receipts, and renewal reminders.","A coordinator can help you ask the right office, but cannot approve or issue a permit."]'::jsonb,
        'Example source — to be confirmed by the council',
        '2026-12-20',
        'Ask for registration help',
        '/access?mode=help',
        20,
        true
    ),
    (
        'guide-practice-record',
        'formalization',
        'Prepare a simple record of your practice',
        'A short, current record makes council registration and conversations with other offices easier. Your record can be adjusted later through your profile.',
        '["Write what you make or do, your creative domain and sub-sector, and the skills you use.","List a few example works in plain words if you do not have an online portfolio.","Keep your general location current, but never enter a street address in the prototype."]'::jsonb,
        'Example source — to be confirmed by the council',
        '2026-12-20',
        'See what intake asks for',
        '/access?mode=signup',
        30,
        true
    ),
    (
        'guide-work-records',
        'ip',
        'Keep dated records of your work',
        'Dated drafts, original files, and written agreements help explain what you made and when. They are practical records, not a substitute for legal advice or registration.',
        '["Keep early drafts, final files, and dated notes for client or collaboration work.","Save briefs, messages, or simple agreements that describe who owns or may use the work.","Store copies in more than one place so a lost device does not erase your records."]'::jsonb,
        'Example source — to be confirmed by the council',
        '2026-12-20',
        'Register your practice with the council',
        '/access?mode=signup',
        40,
        true
    ),
    (
        'guide-copyright-questions',
        'ip',
        'Copyright and ownership questions need an authorized adviser',
        'This service does not register intellectual property or decide who owns a work. Questions about copyright, licensing, trademarks, or contracts should go to an authorized adviser.',
        '["Read the terms of a commission, contest, or collaboration before you sign or accept.","Ask before giving away rights you want to keep, and keep a copy of what you agreed.","The council can point you toward support, but it cannot give legal advice or guarantee protection."]'::jsonb,
        'Example source — to be confirmed by the council',
        '2026-12-20',
        NULL,
        NULL,
        50,
        true
    ),
    (
        'guide-registration-help',
        'support',
        'Get help registering in person',
        'A barangay or school coordinator can sit with you and help capture the same intake step by step. Assistance is not a substitute for your own choices or consent.',
        '["You can register without a portfolio website or personal device.","Ask for coordinator-mediated follow-up if you prefer the council to coordinate through a coordinator.","You choose whether to appear in the public directory; saying no does not affect support."]'::jsonb,
        'Example source — to be confirmed by the council',
        '2026-12-20',
        'Ask for registration help',
        '/access?mode=help',
        60,
        true
    ),
    (
        'guide-directory-visibility',
        'support',
        'Choose whether to appear in the public directory',
        'Your public listing is a separate choice and starts off. Only a verified, opted-in profile whose public content was approved appears in the directory.',
        '["Private contact details and work examples you did not mark for public display never appear publicly.","Turning listing off removes the directory entry without changing your membership or support eligibility.","Changed public details wait for council review before appearing again."]'::jsonb,
        'Example source — to be confirmed by the council',
        '2026-12-20',
        'Start or sign in to your record',
        '/access?mode=signup',
        70,
        true
    ),
    (
        'guide-opportunities',
        'support',
        'Use opportunities and referrals to find support',
        'Published opportunities show fictional clinics, workshops, and other support. A verified creative can express interest, and the council can also invite suitable creatives.',
        '["Each opportunity shows eligibility, cost, capacity, deadline, and the next step.","Accepting an offer does not reserve a place until the council confirms capacity and gives instructions.","Attendance is recorded separately from an offer and is never presented as paid work or income."]'::jsonb,
        'Example source — to be confirmed by the council',
        '2026-12-20',
        'Browse opportunities',
        '/opportunities',
        80,
        true
    )
ON CONFLICT (slug) DO NOTHING;
