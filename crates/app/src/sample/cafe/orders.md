# How orders work

A guest orders, the till adds up, they pay, and the till says what goes back.

- **Prices are in cents.** Adding up tenths of a euro as decimals loses cents sooner or later.
- **The menu is in one place**, `src/order.js`. What is not on it cannot be ordered.
- **The till never gives back more than was paid.** If too little was paid, it refuses and says how much is missing.

## Next

1. Allergens beside each thing on the menu.
2. A code on each table, so that guests order from where they sit.
