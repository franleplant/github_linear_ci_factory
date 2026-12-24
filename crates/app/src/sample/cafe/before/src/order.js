/** What each thing costs, in cents. */
export const menu = { coffee: 280, tea: 240, cake: 390 };

/** What an order comes to. `order` says how many of each thing. */
export function total(order) {
  return Object.entries(order).reduce((sum, [name, count]) => {
    if (!(name in menu)) throw new Error(`There is no ${name} on the menu.`);
    return sum + menu[name] * count;
  }, 0);
}

/** What goes back to the guest. */
export function change(paid, due) {
  return paid - due;
}
