-- Phase 6: Multi-channel communications (SMTP email, WhatsApp Cloud API, SMS)

ALTER TABLE email_outbox ADD COLUMN channel TEXT NOT NULL DEFAULT 'email'
    CHECK (channel IN ('email', 'whatsapp', 'sms'));

ALTER TABLE email_outbox ADD COLUMN recipient_phone TEXT NOT NULL DEFAULT '';

-- Default WhatsApp Cloud API settings (optional; offline-safe)
INSERT OR IGNORE INTO setting (key, value) VALUES ('whatsapp_enabled', 'false');
INSERT OR IGNORE INTO setting (key, value) VALUES ('whatsapp_phone_number_id', '');
INSERT OR IGNORE INTO setting (key, value) VALUES ('whatsapp_api_version', 'v21.0');

-- Default SMS settings (Africa's Talking, Kenya-first; optional & offline-safe)
INSERT OR IGNORE INTO setting (key, value) VALUES ('sms_enabled', 'false');
INSERT OR IGNORE INTO setting (key, value) VALUES ('sms_provider', 'africastalking');
INSERT OR IGNORE INTO setting (key, value) VALUES ('sms_env', 'sandbox');
INSERT OR IGNORE INTO setting (key, value) VALUES ('sms_username', 'sandbox');
INSERT OR IGNORE INTO setting (key, value) VALUES ('sms_sender_id', '');
