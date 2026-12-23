SELECT
    (cost - AVG(cost) OVER ()) / STDDEV_SAMP(cost) OVER () AS cost_scaled
FROM purchases
