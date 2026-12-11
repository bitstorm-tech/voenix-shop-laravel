-- Maps the TypeScript shop's schema `voenix` (at its migration V50) onto this application's tables.
-- Runs inside the transaction of `legacy:import`, which checks the input before and the row counts
-- after. Source ids are kept; the secrets of the production destinations follow in Rust.

-- The source stores timestamptz, this schema UTC timestamps without zone...
SET LOCAL TimeZone = 'UTC';
-- The pool's 30 s limit is for requests; copying a large table takes longer...
SET LOCAL statement_timeout = 0;

-- A table a later migration adds must be sorted into the TRUNCATE below or into the kept ones here...
DO $$
DECLARE
    unlisted text;
BEGIN
    SELECT string_agg(tablename, ', ' ORDER BY tablename) INTO unlisted
    FROM pg_tables
    WHERE schemaname = current_schema()
        AND tablename <> ALL (ARRAY[
            'countries', 'vats', 'suppliers', 'prices', 'article_categories', 'article_subcategories', 'mugs',
            'mug_variants', 'production_destinations', 'spod_articles', 'spod_appearances', 'spod_images',
            'spod_size_measurements', 'spod_variants', 'prompt_categories', 'prompt_subcategories', 'prompt_slots',
            'prompt_slot_variants', 'prompts', 'prompt_prompt_slot_variant', 'promotions', 'users', 'access_tokens',
            'sessions', 'cache', 'magic_coin_balances', 'magic_coin_requests', 'magic_coin_request_blocks',
            'print_images', 'carts', 'cart_items', 'promotion_reservations', 'orders', 'order_items', 'order_events',
            'payments', 'promotion_redemptions', 'production_requests', 'production_jobs', 'production_job_items',
            'production_deliveries', 'production_spod_orders', 'production_spod_designs', 'operations_findings',
            'outbox_mails', 'jobs', 'failed_jobs', 'job_batches', 'job_batch_jobs',
            'migrations', 'cache_locks', 'operations_last_scan',
            -- the test databases' marker
            'refreshed_database'
        ]);
    IF unlisted IS NOT NULL THEN
        RAISE EXCEPTION 'The import does not know these tables: %', unlisted;
    END IF;
END $$;

-- What this schema refuses but the source let through, all listed at once for the dry run.
DO $$
DECLARE
    problems text;
BEGIN
    SELECT string_agg(problem, E'\n') INTO problems FROM (
        SELECT 'order items without a print image: ' || string_agg(id::text, ', ')
        FROM voenix.order_items WHERE print_image_id IS NULL HAVING count(*) > 0
        UNION ALL
        SELECT 'countries without a two-letter code: ' || string_agg(id::text, ', ')
        FROM voenix.countries WHERE country_code !~ '^[A-Za-z]{2}$' HAVING count(*) > 0
        UNION ALL
        SELECT 'promotions above 100 % or with a fractional amount: ' || string_agg(id::text, ', ')
        FROM voenix.promotions
        WHERE (discount_type = 'PERCENTAGE' AND discount_value > 100)
            OR (discount_type = 'FIXED_AMOUNT' AND discount_value <> trunc(discount_value))
        HAVING count(*) > 0
        UNION ALL
        SELECT 'promotions that end before they start: ' || string_agg(id::text, ', ')
        FROM voenix.promotions WHERE starts_at > ends_at HAVING count(*) > 0
        UNION ALL
        SELECT 'orders with a phone number over 50 characters: ' || string_agg(id::text, ', ')
        FROM voenix.orders WHERE length(phone) > 50 HAVING count(*) > 0
        UNION ALL
        SELECT 'promotion redemptions of deleted customers: ' || string_agg(r.id::text, ', ')
        FROM voenix.promotion_redemptions r
        WHERE r.user_id IS NOT NULL AND NOT EXISTS (SELECT 1 FROM voenix.users u WHERE u.id = r.user_id)
        HAVING count(*) > 0
    ) found(problem);
    IF problems IS NOT NULL THEN
        RAISE EXCEPTION E'Fix these in the source first:\n%', problems;
    END IF;
END $$;

TRUNCATE
    countries, vats, suppliers, prices,
    article_categories, article_subcategories, mugs, mug_variants,
    production_destinations, spod_articles, spod_appearances, spod_images, spod_size_measurements, spod_variants,
    prompt_categories, prompt_subcategories, prompt_slots, prompt_slot_variants, prompts, prompt_prompt_slot_variant,
    promotions, users, access_tokens, sessions, cache,
    magic_coin_balances, magic_coin_requests, magic_coin_request_blocks, print_images,
    carts, cart_items, promotion_reservations, orders, order_items, order_events, payments, promotion_redemptions,
    production_requests, production_jobs, production_job_items, production_deliveries,
    production_spod_orders, production_spod_designs, operations_findings, outbox_mails,
    jobs, failed_jobs, job_batches, job_batch_jobs
RESTART IDENTITY;

INSERT INTO countries (id, name, code, shipping_cost_cents, free_shipping_threshold_cents, created_at, updated_at)
SELECT id, name, upper(country_code), shipping_cost_cents, free_shipping_threshold_cents, now(), now()
FROM voenix.countries;

INSERT INTO vats (id, name, percent, description, is_default, created_at, updated_at)
SELECT id, name, percent, description, is_default, now(), now()
FROM voenix.value_added_taxes;

INSERT INTO suppliers (
    id, name, title, first_name, last_name, street, house_number, city, postal_code, country_id,
    phone_number1, phone_number2, phone_number3, email, website, created_at, updated_at
)
SELECT
    id, name, title, first_name, last_name, street, house_number, city, postal_code, country_id,
    phone_number1, phone_number2, phone_number3, email, website, now(), now()
FROM voenix.suppliers;

INSERT INTO prices (
    id, purchase_vat_id, purchase_calculation_mode, purchase_active_row, purchase_price_input_cents,
    purchase_cost_input_cents, purchase_cost_percent, sales_vat_id, sales_calculation_mode, sales_active_row,
    sales_margin_input_cents, sales_margin_percent, sales_total_input_cents, discount_type, discount_value,
    created_at, updated_at
)
SELECT
    id, purchase_vat_id, purchase_calculation_mode, purchase_active_row, purchase_price_input_cents,
    purchase_cost_input_cents, purchase_cost_percent, sales_vat_id, sales_calculation_mode, sales_active_row,
    sales_margin_input_cents, sales_margin_percent, sales_total_input_cents, discount_type, discount_value,
    now(), now()
FROM voenix.prices;

INSERT INTO article_categories (id, name, description, position, active, created_at, updated_at)
SELECT id, name, description, position, active, now(), now()
FROM voenix.article_categories;

INSERT INTO article_subcategories (
    id, article_category_id, name, description, example_image_filename, position, active, created_at, updated_at
)
SELECT id, category_id, name, description, example_image_filename, position, active, now(), now()
FROM voenix.article_subcategories;

INSERT INTO mugs (
    id, position, name, description_short, description_long, active, article_category_id, article_subcategory_id,
    supplier_id, supplier_article_name, supplier_article_number, price_id, print_aspect_ratio, height_mm,
    diameter_mm, print_template_width_mm, print_template_height_mm, filling_quantity, dishwasher_safe,
    document_format_width_mm, document_format_height_mm, document_format_margin_bottom_mm, created_at, updated_at
)
SELECT
    id, position, name, description_short, description_long, active, category_id, subcategory_id,
    supplier_id, supplier_article_name, supplier_article_number, price_id, print_aspect_ratio, height_mm,
    diameter_mm, print_template_width_mm, print_template_height_mm, filling_quantity, dishwasher_safe,
    document_format_width_mm, document_format_height_mm, document_format_margin_bottom_mm, now(), now()
FROM voenix.article_mugs;

INSERT INTO mug_variants (
    id, mug_id, name, inside_color_code, outside_color_code, is_default, active, example_image_filename,
    created_at, updated_at
)
SELECT
    id, article_id, name, inside_color_code, outside_color_code, is_default, active, example_image_filename,
    now(), now()
FROM voenix.article_mug_variants;

-- The secret is sealed with the old key; `legacy:import` writes it again with this application's...
INSERT INTO production_destinations (
    id, supplier_id, channel, label, enabled, notification_email, notification_name, host, port, username,
    host_key_fingerprint, remote_path, environment, secret, timeout_seconds, created_at, updated_at
)
SELECT
    d.id, d.supplier_id, d.channel, d.label, d.enabled, d.notification_email, d.notification_name,
    sftp.host, sftp.port, sftp.username, sftp.host_key_fingerprint, sftp.remote_path, spod.environment, '',
    coalesce(sftp.timeout_seconds, spod.timeout_seconds), d.created_at, d.updated_at
FROM voenix.production_destinations d
LEFT JOIN voenix.production_destination_sftp sftp ON sftp.id = d.id
LEFT JOIN voenix.production_destination_spod spod ON spod.id = d.id;

INSERT INTO spod_articles (
    id, position, name, description_short, description_long, active, article_category_id, article_subcategory_id,
    supplier_id, price_id, production_destination_id, environment, spreadconnect_article_id, synced_at,
    missing_since, product_type_id, product_type_name, hotspot, print_frame_left_pct, print_frame_top_pct,
    print_frame_width_pct, print_frame_height_pct, print_mask, size_chart_image_filename, size_chart_url,
    created_at, updated_at
)
SELECT
    id, position, name, description_short, description_long, active, category_id, subcategory_id,
    supplier_id, price_id, spod_destination_id, spod_environment, spod_article_id, spod_synced_at,
    spod_missing_since, spod_product_type_id, spod_product_type_name, spod_hotspot, print_frame_left_pct,
    print_frame_top_pct, print_frame_width_pct, print_frame_height_pct, print_mask, size_chart_image_filename,
    spod_size_chart_url, now(), now()
FROM voenix.article_spod_articles;

INSERT INTO spod_appearances (id, spod_article_id, spreadconnect_appearance_id, color_name, color_hex, position)
SELECT id, article_id, spod_appearance_id, color_name, color_hex, position
FROM voenix.article_spod_appearances;

INSERT INTO spod_images (id, spod_appearance_id, role, position, spreadconnect_image_id, filename, source_url)
SELECT id, appearance_id, role, position, spod_image_id, filename, source_url
FROM voenix.article_spod_images;

INSERT INTO spod_size_measurements (spod_article_id, size_id, name, value_mm)
SELECT article_id, spod_size_id, name, value_mm
FROM voenix.article_spod_size_measurements;

INSERT INTO spod_variants (
    id, spod_article_id, spod_appearance_id, size_label, product_type_id, size_id, spreadconnect_variant_id, sku,
    is_default, active, spod_stock
)
SELECT
    id, article_id, appearance_id, size_label, spod_product_type_id, spod_size_id, spod_variant_id, sku,
    is_default, active, spod_stock
FROM voenix.article_spod_variants;

INSERT INTO prompt_categories (id, name, position, active, created_at, updated_at)
SELECT id, name, position, active, now(), now()
FROM voenix.prompt_categories;

INSERT INTO prompt_subcategories (id, prompt_category_id, name, description, position, active, created_at, updated_at)
SELECT id, category_id, name, description, position, active, now(), now()
FROM voenix.prompt_subcategories;

INSERT INTO prompt_slots (id, name, position, created_at, updated_at)
SELECT id, name, position, now(), now()
FROM voenix.prompt_slots;

INSERT INTO prompt_slot_variants (id, prompt_slot_id, name, prompt, description, created_at, updated_at)
SELECT id, slot_id, name, prompt, description, now(), now()
FROM voenix.prompt_slot_variants;

INSERT INTO prompts (
    id, position, title, prompt_text, prompt_category_id, prompt_subcategory_id, example_image_filename, price_id,
    llm, active, archived, created_at, updated_at
)
SELECT
    id, position, title, prompt_text, category_id, subcategory_id, example_image_filename, price_id,
    llm, active, archived, now(), now()
FROM voenix.prompts;

INSERT INTO prompt_prompt_slot_variant (prompt_id, prompt_slot_variant_id)
SELECT prompt_id, slot_variant_id
FROM voenix.prompt_slot_variant_mappings;

INSERT INTO promotions (
    id, name, coupon_code, discount_type, discount_value, starts_at, ends_at, usage_limit_total,
    usage_limit_per_user, is_active, created_at, updated_at
)
SELECT
    id, name, coupon_code, discount_type, discount_value, starts_at, ends_at, usage_limit_total,
    usage_limit_per_user, is_active, now(), now()
FROM voenix.promotions;

-- The source keeps the billing columns empty unless the customer chose a separate billing address.
-- Its supplier portal needs the role and the link, this one only the link...
INSERT INTO users (
    id, email, email_verified_at, password, created_at, updated_at, is_admin, is_customer, supplier_id,
    shipping_address, billing_address, has_separate_billing_address
)
SELECT
    u.id,
    lower(u.email),
    CASE WHEN u.email_confirmed THEN u.created_at END,
    u.password_hash,
    u.created_at,
    u.created_at,
    EXISTS (SELECT 1 FROM voenix.user_roles r WHERE r.user_id = u.id AND r.role = 'ADMIN'),
    EXISTS (SELECT 1 FROM voenix.user_roles r WHERE r.user_id = u.id AND r.role = 'CUSTOMER'),
    CASE WHEN EXISTS (SELECT 1 FROM voenix.user_roles r WHERE r.user_id = u.id AND r.role = 'SUPPLIER')
        THEN u.supplier_id END,
    CASE WHEN num_nonnulls(
        u.shipping_first_name, u.shipping_last_name, u.shipping_street, u.shipping_house_number,
        u.shipping_postal_code, u.shipping_city, u.shipping_country, u.shipping_phone
    ) > 0 THEN jsonb_build_object(
        'first_name', u.shipping_first_name, 'last_name', u.shipping_last_name, 'street', u.shipping_street,
        'house_number', u.shipping_house_number, 'postal_code', u.shipping_postal_code, 'city', u.shipping_city,
        'country', u.shipping_country, 'phone', u.shipping_phone
    ) END,
    CASE WHEN u.has_separate_billing_address AND num_nonnulls(
        u.billing_first_name, u.billing_last_name, u.billing_street, u.billing_house_number,
        u.billing_postal_code, u.billing_city, u.billing_country, u.billing_phone
    ) > 0 THEN jsonb_build_object(
        'first_name', u.billing_first_name, 'last_name', u.billing_last_name, 'street', u.billing_street,
        'house_number', u.billing_house_number, 'postal_code', u.billing_postal_code, 'city', u.billing_city,
        'country', u.billing_country, 'phone', u.billing_phone
    ) END,
    u.has_separate_billing_address
FROM voenix.users u;

INSERT INTO magic_coin_balances (id, user_id, guest_token, balance, created_at, updated_at)
SELECT id, user_id, guest_session_token, balance, created_at, updated_at
FROM voenix.magic_coins;

INSERT INTO magic_coin_requests (
    id, user_id, status, granted_coins, blocked_user, decided_by_user_id, decided_at, created_at, updated_at
)
SELECT
    id, user_id, status, granted_coins, blocked_user, decided_by_user_id, decided_at, created_at,
    coalesce(decided_at, created_at)
FROM voenix.magic_coin_requests;

INSERT INTO magic_coin_request_blocks (user_id, blocked_by_user_id, created_at, updated_at)
SELECT user_id, blocked_by_user_id, blocked_at, blocked_at
FROM voenix.magic_coin_request_blocks;

INSERT INTO print_images (id, filename, guest_token, user_id, created_at, updated_at)
SELECT id, filename, guest_session_token, user_id, created_at, created_at
FROM voenix.print_images;

INSERT INTO carts (id, user_id, guest_token, status, promotion_id, created_at, updated_at)
SELECT id, user_id, guest_session_token, status, promotion_id, created_at, updated_at
FROM voenix.carts;

-- Mug and SPOD variants share one id sequence in the source, so the id alone tells them apart. A
-- line without a print image cannot be ordered there either and is left behind...
INSERT INTO cart_items (
    id, cart_id, mug_variant_id, spod_variant_id, quantity, price_cents, prompt_id, prompt_price_cents,
    print_image_id, position, created_at, updated_at
)
SELECT
    i.id, i.cart_id, mug.id, spod.id, i.quantity, i.price_cents, i.prompt_id, i.prompt_price_cents,
    i.print_image_id, i.position, i.created_at, i.updated_at
FROM voenix.cart_items i
LEFT JOIN voenix.article_mug_variants mug ON mug.id = i.variant_id
LEFT JOIN voenix.article_spod_variants spod ON spod.id = i.variant_id
WHERE i.print_image_id IS NOT NULL;

INSERT INTO promotion_reservations (id, promotion_id, cart_id, user_id, created_at)
SELECT id, promotion_id, cart_id, user_id, created_at
FROM voenix.promotion_reservations;

INSERT INTO orders (
    id, cart_id, user_id, guest_token, promotion_id, access_token, status,
    shipping_first_name, shipping_last_name, shipping_street, shipping_house_number, shipping_postal_code,
    shipping_city, shipping_country, billing_first_name, billing_last_name, billing_street, billing_house_number,
    billing_postal_code, billing_city, billing_country, email, phone, subtotal_cents, shipping_cost_cents,
    discount_cents, total_cents, created_at, updated_at
)
SELECT
    id, cart_id, user_id, guest_session_token, promotion_id, access_token, status,
    shipping_first_name, shipping_last_name, shipping_street, shipping_house_number, shipping_postal_code,
    shipping_city, shipping_country, billing_first_name, billing_last_name, billing_street, billing_house_number,
    billing_postal_code, billing_city, billing_country, email, phone, subtotal_cents, shipping_cost_cents,
    discount_cents, total_cents, created_at, updated_at
FROM voenix.orders;

INSERT INTO order_items (
    id, order_id, position, article_type, article_id, variant_id, article_name, variant_name,
    supplier_article_number, print_template_width_mm, print_template_height_mm, document_format_width_mm,
    document_format_height_mm, document_format_margin_bottom_mm, spod_hotspot, vat_percent, quantity, price_cents,
    prompt_price_cents, prompt_id, print_image_id, created_at, updated_at
)
SELECT
    id, order_id, position, article_type, article_id, variant_id, article_name, variant_name,
    supplier_article_number, print_template_width_mm, print_template_height_mm, document_format_width_mm,
    document_format_height_mm, document_format_margin_bottom_mm, spod_hotspot, vat_percent, quantity, price_cents,
    prompt_price_cents, prompt_id, print_image_id, created_at, created_at
FROM voenix.order_items;

INSERT INTO order_events (id, order_id, occurred_at, kind, actor_type, actor_id, cause, details, note)
SELECT id, order_id, occurred_at, kind, actor_type, actor_id, cause, details, note
FROM voenix.order_events;

INSERT INTO payments (
    id, order_id, mollie_payment_id, status, amount_cents, checkout_url, refunded_amount_cents,
    charged_back_amount_cents, created_at, updated_at
)
SELECT
    id, order_id, mollie_payment_id, status, amount_cents, checkout_url, refunded_amount_cents,
    charged_back_amount_cents, created_at, updated_at
FROM voenix.payments;

INSERT INTO promotion_redemptions (id, promotion_id, user_id, redeemed_at, order_id)
SELECT id, promotion_id, user_id, redeemed_at, order_id
FROM voenix.promotion_redemptions;

INSERT INTO production_requests (id, order_id, attempt_count, last_error_code, created_at, processed_at, cancelled_at)
SELECT id, order_id, attempt_count, last_error_code, created_at, processed_at, cancelled_at
FROM voenix.production_requests;

INSERT INTO production_jobs (
    id, order_id, supplier_id, fulfillment_channel, file_name, content_sha256, generation_attempt_count,
    last_generation_error_code, created_at, generated_at, prepared_at, shipped_at, shipped_by_user_id,
    shipped_by_channel, shipping_carrier, shipping_carrier_reported, tracking_number
)
SELECT
    j.id, r.order_id, j.supplier_id, j.fulfillment_channel, j.file_name, j.content_sha256,
    j.generation_attempt_count, j.last_generation_error_code, j.created_at, j.generated_at, j.prepared_at,
    j.shipped_at, j.shipped_by_user_id, j.shipped_by_channel, j.shipping_carrier, j.shipping_carrier_reported,
    j.tracking_number
FROM voenix.production_jobs j
JOIN voenix.production_requests r ON r.id = j.request_id;

INSERT INTO production_job_items (
    production_job_id, position, article_name, variant_name, supplier_article_number, quantity
)
SELECT production_job_id, position, article_name, variant_name, supplier_article_number, quantity
FROM voenix.production_job_items
ORDER BY production_job_id, position;

INSERT INTO production_deliveries (
    id, production_job_id, production_destination_id, attempt_count, last_error_code, created_at, delivered_at
)
SELECT id, production_job_id, destination_id, attempt_count, last_error_code, created_at, delivered_at
FROM voenix.production_deliveries;

INSERT INTO production_spod_orders (
    production_job_id, external_reference, create_state, create_ambiguous_count, attempt_count, last_error_code,
    blocked_alerted_at, created_at, confirmed_at, remote_state
)
SELECT
    production_job_id, external_reference, create_state, create_ambiguous_count, attempt_count, last_error_code,
    blocked_alerted_at, created_at, confirmed_at, remote_state
FROM voenix.production_spod_orders
ORDER BY production_job_id;

INSERT INTO production_spod_designs (production_job_id, position, design_id, created_at)
SELECT production_job_id, position, design_id, created_at
FROM voenix.production_spod_designs
ORDER BY production_job_id, position;

-- An email finding names a row of the source's mail queue, which stays behind...
INSERT INTO operations_findings (
    id, kind, subject_type, subject_id, order_id, since, attempt_count, last_error_code, first_seen_at,
    last_seen_at, alerted_at, resolved_at
)
SELECT
    id, kind, subject_type, subject_id, order_id, since, attempt_count, last_error_code, first_seen_at,
    last_seen_at, alerted_at, resolved_at
FROM voenix.operations_findings
WHERE subject_type <> 'EMAIL';

-- Ids the source handed out stay taken, even those of deleted rows: its orders start at 11000
-- because an older shop already printed lower numbers...
DO $$
DECLARE
    pair text[];
    source_last bigint;
BEGIN
    FOREACH pair SLICE 1 IN ARRAY ARRAY[
        ['countries', 'countries'], ['vats', 'value_added_taxes'], ['suppliers', 'suppliers'], ['prices', 'prices'],
        ['article_categories', 'article_categories'], ['article_subcategories', 'article_subcategories'],
        ['mugs', 'article_identities'], ['mug_variants', 'article_variant_identities'],
        ['production_destinations', 'production_destinations'], ['spod_articles', 'article_identities'],
        ['spod_appearances', 'article_spod_appearances'], ['spod_images', 'article_spod_images'],
        ['spod_variants', 'article_variant_identities'], ['prompt_categories', 'prompt_categories'],
        ['prompt_subcategories', 'prompt_subcategories'], ['prompt_slots', 'prompt_slots'],
        ['prompt_slot_variants', 'prompt_slot_variants'], ['prompts', 'prompts'], ['promotions', 'promotions'],
        ['users', 'users'], ['magic_coin_balances', 'magic_coins'], ['magic_coin_requests', 'magic_coin_requests'],
        ['print_images', 'print_images'], ['carts', 'carts'], ['cart_items', 'cart_items'],
        ['promotion_reservations', 'promotion_reservations'], ['orders', 'orders'], ['order_items', 'order_items'],
        ['order_events', 'order_events'], ['payments', 'payments'], ['promotion_redemptions', 'promotion_redemptions'],
        ['production_requests', 'production_requests'], ['production_jobs', 'production_jobs'],
        ['production_deliveries', 'production_deliveries'], ['operations_findings', 'operations_findings']
    ] LOOP
        EXECUTE format(
            'SELECT CASE WHEN is_called THEN last_value ELSE 0 END FROM %s',
            pg_get_serial_sequence('voenix.' || pair[2], 'id')
        ) INTO source_last;
        EXECUTE format(
            'SELECT setval(pg_get_serial_sequence(%L, ''id''), greatest(max(id), %s)) FROM %I
            HAVING greatest(max(id), %s) > 0',
            pair[1], source_last, pair[1], source_last
        );
    END LOOP;
END $$;
