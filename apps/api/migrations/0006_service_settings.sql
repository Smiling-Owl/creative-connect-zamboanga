CREATE TABLE service_settings (
    key text PRIMARY KEY,
    value text NOT NULL,
    updated_by_user_id uuid REFERENCES users(id) ON DELETE SET NULL,
    updated_at timestamptz NOT NULL DEFAULT now()
);

INSERT INTO service_settings (key, value)
VALUES (
    'council_inquiry_route',
    'Council-mediated inquiry (pending official ZCCC contact route)'
)
ON CONFLICT (key) DO NOTHING;
