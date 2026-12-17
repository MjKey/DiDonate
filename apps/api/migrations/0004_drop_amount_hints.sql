-- Amount hint and preset amounts were removed from the website UI and API.
ALTER TABLE donation_pages DROP COLUMN IF EXISTS min_amount_hint;
ALTER TABLE donation_pages DROP COLUMN IF EXISTS preset_amounts_json;
