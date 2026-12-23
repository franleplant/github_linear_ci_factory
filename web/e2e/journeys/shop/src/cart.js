/** What is in the cart. Prices are in cents. */
export function add(cart, tea) {
  const same = cart.find((line) => line.name === tea.name);
  if (same) same.count += 1;
  else cart.push({ ...tea, count: 1 });
  return cart;
}

/** What the customer pays, in cents. */
export function total(cart) {
  return cart.reduce((sum, line) => sum + line.price, 0);
}

export const show = (cents) => (cents / 100).toFixed(2);
