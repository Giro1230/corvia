-- The language a person picked; the web uses it on every device. NULL: never picked.
ALTER TABLE users ADD COLUMN lang text CHECK (lang IN ('ko', 'en', 'ja'));
