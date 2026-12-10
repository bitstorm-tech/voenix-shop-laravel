-- A small shop in the source schema: catalog, an admin, a supplier login, a customer whose paid
-- order went to production, and a guest with an open cart. The secrets are sealed with the key
-- `legacy-secrets-key`; the customer's password is "old secret".

CREATE TABLE voenix.schema_migrations (
    version integer PRIMARY KEY,
    name text NOT NULL,
    checksum text NOT NULL,
    applied_at timestamptz NOT NULL DEFAULT now()
);
INSERT INTO voenix.schema_migrations (version, name, checksum)
VALUES (47, 'order_items_vat_percent', '-'), (48, 'article_mug_document_format_required', '-');

INSERT INTO voenix.countries (id, name, country_code, shipping_cost_cents, free_shipping_threshold_cents)
VALUES (1, 'Germany', 'DE', 490, 5000), (2, 'Austria', 'at', 690, NULL);

INSERT INTO voenix.value_added_taxes (id, name, percent, description, is_default)
VALUES (1, 'MwSt 19', 19, NULL, true);

INSERT INTO voenix.suppliers (id, name, city, country_id) VALUES (1, 'Druckerei Nord', 'Hamburg', 1);

INSERT INTO voenix.prices (
    id, purchase_vat_id, purchase_calculation_mode, purchase_active_row, purchase_price_input_cents,
    purchase_cost_input_cents, purchase_cost_percent, sales_vat_id, sales_calculation_mode, sales_active_row,
    sales_margin_input_cents, sales_margin_percent, sales_total_input_cents
)
SELECT id, 1, 'NET', 'COST', 500, 0, 0, 1, 'GROSS', 'TOTAL', 0, 0, 1999 FROM generate_series(1, 3) id;

INSERT INTO voenix.article_types (article_type) VALUES ('MUG'), ('SPOD');
INSERT INTO voenix.article_identities (id, article_type) VALUES (10, 'MUG'), (20, 'SPOD');
INSERT INTO voenix.article_variant_identities (id, article_id, article_type) VALUES (100, 10, 'MUG'), (201, 20, 'SPOD');

INSERT INTO voenix.article_categories (id, name, position, active) VALUES (1, 'Tassen', 1, true);

INSERT INTO voenix.article_mugs (
    id, position, name, description_short, description_long, active, category_id, supplier_id, price_id,
    height_mm, diameter_mm, print_template_width_mm, print_template_height_mm, dishwasher_safe,
    document_format_width_mm, document_format_height_mm, document_format_margin_bottom_mm
)
VALUES (10, 1, 'Classic Mug', 'Weiß und rund', 'Eine Tasse.', true, 1, 1, 1, 95, 82, 200, 90, true, 210, 100, 5);
INSERT INTO voenix.article_mug_variants (
    id, article_id, name, inside_color_code, outside_color_code, is_default, active, example_image_filename
)
VALUES (100, 10, 'Weiß', '#ffffff', '#ffffff', true, true, 'mug-example.webp');

INSERT INTO voenix.production_destinations (id, supplier_id, channel, label, enabled, created_at, updated_at)
VALUES
    (1, 1, 'SFTP', 'Druckerei SFTP', true, '2025-03-01 10:00:00+01', '2025-03-01 10:00:00+01'),
    (2, 1, 'SPOD', 'Spreadconnect', true, '2025-03-01 10:00:00+01', '2025-03-01 10:00:00+01');
INSERT INTO voenix.production_destination_sftp (
    id, channel, host, port, username, password, host_key_fingerprint, remote_path, timeout_seconds
)
VALUES (
    1, 'SFTP', 'sftp.example.com', 22, 'voenix', 'enc:v1:lqMhyYaFR16EGi42pGGsmiWL4WAzMTi7JW43KSL-PEM0CQTlEg',
    'SHA256:abc', '/in', 30
);
INSERT INTO voenix.production_destination_spod (id, channel, environment, access_token, timeout_seconds)
VALUES (2, 'SPOD', 'PRODUCTION', 'enc:v1:I9-1JipWqXvRB-6VG1bTc7WHBGm7Y7ryTy8bbe-PSWt4a_A9yBY', 20);

INSERT INTO voenix.article_spod_articles (
    id, position, name, description_short, description_long, active, category_id, supplier_id, price_id,
    spod_destination_id, spod_environment, spod_article_id, spod_synced_at, spod_product_type_id,
    spod_product_type_name
)
VALUES (
    20, 1, 'Hoodie', 'Warm', 'Ein Hoodie.', false, 1, 1, 2, 2, 'PRODUCTION', 'sc-20', '2025-03-01 10:00:00+01', 5,
    'Hoodie Unisex'
);
INSERT INTO voenix.article_spod_appearances (id, article_id, spod_appearance_id, color_name, color_hex, position)
VALUES (200, 20, 7, 'Black', '#000000', 1);
INSERT INTO voenix.article_spod_variants (
    id, article_id, appearance_id, size_label, spod_product_type_id, spod_size_id, spod_variant_id, sku,
    is_default, active, spod_stock
)
VALUES (201, 20, 200, 'M', 5, 3, 'v-201', 'SKU-201', true, true, 12);
INSERT INTO voenix.article_spod_size_measurements (article_id, spod_size_id, name, value_mm)
VALUES (20, 3, 'Brustweite', 540);

INSERT INTO voenix.prompt_categories (id, name, position, active) VALUES (1, 'Tiere', 1, true);
INSERT INTO voenix.prompts (id, position, title, prompt_text, category_id, price_id, active, archived)
VALUES (1, 1, 'Hund im Anzug', 'A dog in a suit', 1, 3, true, false);
INSERT INTO voenix.prompt_slots (id, name, position) VALUES (1, 'Stil', 1);
INSERT INTO voenix.prompt_slot_variants (id, slot_id, name, prompt) VALUES (1, 1, 'Aquarell', 'watercolor');
INSERT INTO voenix.prompt_slot_variant_mappings (prompt_id, slot_variant_id) VALUES (1, 1);

INSERT INTO voenix.promotions (id, name, discount_type, discount_value, coupon_code, coupon_code_normalized, is_active)
VALUES (1, 'Sommer', 'PERCENTAGE', 10, 'Sommer', 'SOMMER', true);

INSERT INTO voenix.users (
    id, email, email_confirmed, password_hash, created_at, supplier_id, shipping_first_name, shipping_last_name,
    shipping_street, shipping_house_number, shipping_postal_code, shipping_city, shipping_country, shipping_phone,
    billing_first_name, has_separate_billing_address
)
VALUES
    (1, 'Admin@Voenix.de', true, 'v1$1000$MDEyMzQ1Njc4OWFiY2RlZg$3Awqj0Sm0lHb04efDFBKyjI3pQa+eJPr/jTnIfDOxKk',
     '2025-01-10 09:00:00+01', NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, false),
    (2, 'Kundin@Example.com', true, 'v1$1000$MDEyMzQ1Njc4OWFiY2RlZg$3Awqj0Sm0lHb04efDFBKyjI3pQa+eJPr/jTnIfDOxKk',
     '2025-02-01 12:30:00+01', NULL, 'Ada', 'Lovelace', 'Hauptstraße', '1', '20095', 'Hamburg', 'DE',
     '+49 40 123', 'Stale', false),
    (3, 'druck@example.com', true, 'v1$1000$MDEyMzQ1Njc4OWFiY2RlZg$3Awqj0Sm0lHb04efDFBKyjI3pQa+eJPr/jTnIfDOxKk',
     '2025-02-02 08:00:00+01', 1, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, false),
    (4, 'unbestaetigt@example.com', false, 'v1$1000$MDEyMzQ1Njc4OWFiY2RlZg$3Awqj0Sm0lHb04efDFBKyjI3pQa+eJPr/jTnIfDOxKk',
     '2025-02-03 08:00:00+01', NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, false);
INSERT INTO voenix.user_roles (user_id, role)
VALUES (1, 'ADMIN'), (2, 'CUSTOMER'), (3, 'SUPPLIER'), (4, 'CUSTOMER');

INSERT INTO voenix.magic_coins (id, user_id, balance) VALUES (1, 2, 5);
INSERT INTO voenix.magic_coins (id, guest_session_token, balance)
VALUES (2, 'g7DoUuW2PK1+0bH3ZpQ7Xr0y2h2X6m1E9xQyY3o8z5tJ4wV6uN0cB2aL9sK7dF1e', 3);

INSERT INTO voenix.print_images (id, filename, user_id, created_at)
VALUES (1, '0b5a4b44-1111-4c4b-9a3e-5d2f4f1b2a01.webp', 2, '2025-02-10 10:00:00+01');
INSERT INTO voenix.print_images (id, filename, guest_session_token, created_at)
VALUES (2, '0b5a4b44-2222-4c4b-9a3e-5d2f4f1b2a02.webp',
        'g7DoUuW2PK1+0bH3ZpQ7Xr0y2h2X6m1E9xQyY3o8z5tJ4wV6uN0cB2aL9sK7dF1e', '2025-02-11 10:00:00+01');

INSERT INTO voenix.carts (id, user_id, status, created_at, updated_at)
VALUES (1, 2, 'CHECKED_OUT', '2025-02-10 10:05:00+01', '2025-02-10 10:10:00+01');
INSERT INTO voenix.carts (id, guest_session_token, status)
VALUES (2, 'g7DoUuW2PK1+0bH3ZpQ7Xr0y2h2X6m1E9xQyY3o8z5tJ4wV6uN0cB2aL9sK7dF1e', 'ACTIVE');
INSERT INTO voenix.cart_items (
    id, cart_id, article_id, variant_id, quantity, price_cents, prompt_id, prompt_price_cents, print_image_id, position
)
VALUES
    (1, 1, 10, 100, 1, 1999, 1, 0, 1, 1),
    (2, 2, 20, 201, 2, 3499, NULL, 0, 2, 1),
    (3, 2, 10, 100, 1, 1999, NULL, 0, NULL, 2);

INSERT INTO voenix.orders (
    id, cart_id, user_id, access_token, status, shipping_first_name, shipping_last_name, shipping_street,
    shipping_house_number, shipping_postal_code, shipping_city, shipping_country, billing_first_name,
    billing_last_name, billing_street, billing_house_number, billing_postal_code, billing_city, billing_country,
    email, phone, subtotal_cents, shipping_cost_cents, discount_cents, total_cents, created_at, updated_at
)
VALUES (
    11000, 1, 2, 'pV8f1oQz3bW6yK2sN9tR4mX7cA0eH5jL1uD8gF3iB6k', 'PAID', 'Ada', 'Lovelace', 'Hauptstraße', '1',
    '20095', 'Hamburg', 'DE', 'Ada', 'Lovelace', 'Hauptstraße', '1', '20095', 'Hamburg', 'DE',
    'kundin@example.com', '+49 40 123', 1999, 490, 0, 2489, '2025-02-10 10:10:00+01', '2025-02-10 10:12:00+01'
);
-- Orders up to 11040 were handed out; the later ones are gone.
SELECT setval('voenix.orders_id_seq', 11040);
INSERT INTO voenix.order_items (
    id, order_id, position, article_id, variant_id, article_name, variant_name, supplier_article_number,
    print_template_width_mm, print_template_height_mm, document_format_width_mm, document_format_height_mm,
    document_format_margin_bottom_mm, quantity, price_cents, prompt_price_cents, prompt_id, print_image_id,
    created_at, article_type, vat_percent
)
VALUES (
    1, 11000, 1, 10, 100, 'Classic Mug', 'Weiß', 'CM-1', 200, 90, 210, 100, 5, 1, 1999, 0, 1, 1,
    '2025-02-10 10:10:00+01', 'MUG', 19
);
INSERT INTO voenix.order_events (id, order_id, occurred_at, kind, actor_type, actor_id, details)
VALUES
    (1, 11000, '2025-02-10 10:10:00+01', 'ORDER_PLACED', 'CUSTOMER', 2, '{}'),
    (2, 11000, '2025-02-10 23:30:00+01', 'ORDER_PAID', 'SYSTEM', NULL, '{"paymentId": 1}');
INSERT INTO voenix.payments (id, order_id, mollie_payment_id, status, amount_cents, checkout_url, created_at, updated_at)
VALUES (1, 11000, 'tr_legacy1', 'PAID', 2489, 'https://www.mollie.com/checkout/tr_legacy1',
        '2025-02-10 10:11:00+01', '2025-02-10 23:30:00+01');

INSERT INTO voenix.production_requests (id, order_id, created_at, processed_at)
VALUES (1, 11000, '2025-02-10 23:30:00+01', '2025-02-10 23:31:00+01');
INSERT INTO voenix.production_jobs (
    id, request_id, supplier_id, file_name, content_sha256, created_at, generated_at, fulfillment_channel
)
VALUES (
    1, 1, 1, 'ORD-11000.pdf', 'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
    '2025-02-10 23:31:00+01', '2025-02-10 23:32:00+01', 'SFTP'
);
INSERT INTO voenix.production_job_items (production_job_id, position, article_name, variant_name, quantity)
VALUES (1, 1, 'Classic Mug', 'Weiß', 1);
INSERT INTO voenix.production_deliveries (id, production_job_id, destination_id, attempt_count, created_at, delivered_at)
VALUES (1, 1, 1, 1, '2025-02-10 23:32:00+01', '2025-02-10 23:33:00+01');

INSERT INTO voenix.operations_findings (
    id, kind, subject_type, subject_id, order_id, since, first_seen_at, last_seen_at, resolved_at
)
VALUES
    (1, 'PAYMENT_UNRESOLVED', 'PAYMENT', 1, 11000, '2025-02-10 10:11:00+01', '2025-02-10 11:00:00+01', '2025-02-10 23:00:00+01', '2025-02-10 23:30:00+01'),
    (2, 'EMAIL_STALLED', 'EMAIL', 7, 11000, '2025-02-10 10:30:00+01', '2025-02-10 11:00:00+01', '2025-02-10 11:00:00+01', NULL);
