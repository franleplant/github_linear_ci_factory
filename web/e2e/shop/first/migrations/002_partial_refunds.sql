ALTER TABLE orders ADD COLUMN refunded_cents INTEGER NOT NULL DEFAULT 0;
UPDATE orders SET refunded_cents = paid WHERE refunded;
ALTER TABLE orders DROP COLUMN refunded;
