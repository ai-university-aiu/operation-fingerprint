-- Compiled dbt model: scale the price column with window statistics.
SELECT
    order_identifier,
    (price - AVG(price) OVER ()) / STDDEV_POP(price) OVER () AS price_scaled
FROM orders
