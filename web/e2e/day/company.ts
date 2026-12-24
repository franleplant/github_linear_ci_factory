// The company whose day this is: a shop for tea and what goes with it, with eight teams.

/** What became of a goal by the end of the day. */
export type Course = "moves" | "nearly" | "waits" | "stuck" | "begins";
export type Goal = { name: string; goal: string; target: string; course: Course; work: string[] };
export type Team = { name: string; handle: string; repo: string; goals: Goal[] };

export const teams: Team[] = [
  {
    name: "Checkout", handle: "checkout", repo: "shop",
    goals: [
      { name: "Pay in under two seconds", goal: "Someone who presses Pay sees the receipt within two seconds, on a slow phone too.", target: "2027-01-15", course: "moves", work: ["Load the payment form ahead of time", "Answer before the receipt is sent", "Stop asking the bank twice", "Keep the cart while the bank answers", "Measure payments on slow phones", "Shrink the pictures on the payment page", "Send the receipt after the answer", "Open one connection to the bank and keep it", "Show a sum while the total is worked out", "Drop the second address check"] },
      { name: "Returns without writing to us", goal: "A customer sends something back without writing to anyone.", target: "2027-02-01", course: "waits", work: ["Let a customer pick what goes back", "Print the label at home", "Give back a part of an order", "Say when the money arrives", "Count returned items into stock", "Remind people of a return they began", "Return a gift without telling who gave it", "Refuse a return after sixty days"] },
    ],
  },
  {
    name: "Search", handle: "search", repo: "shop",
    goals: [
      { name: "Search that forgives typing mistakes", goal: "Someone who types earl gray finds Earl Grey.", target: "2027-01-20", course: "nearly", work: ["Find words with one letter wrong", "Rank what is in stock first", "Suggest what others looked for", "Find teas by where they grow", "Search in German and Spanish", "Keep what was typed when going back", "Find a tea by its old name", "Show why a tea was found", "Answer within a tenth of a second"] },
      { name: "Help people choose", goal: "Someone who knows nothing about tea leaves with one they like.", target: "2027-03-20", course: "begins", work: ["Ask three questions and suggest a tea", "Compare two teas side by side", "Say how strong a tea is", "Show what goes well with it", "Sort by how much caffeine it has", "Write down how to brew each tea"] },
    ],
  },
  {
    name: "Stock", handle: "stock", repo: "warehouse",
    goals: [
      { name: "Never sell what is not there", goal: "Nobody pays for something that has run out.", target: "2027-01-10", course: "stuck", work: ["Hold an item while someone pays", "Let go of items after ten minutes", "Count both warehouses", "Read the supplier's list every hour", "Say when something comes back", "Order again before the shelf is empty", "Compare the count with the shelf every night", "Tell the shop when a box is damaged", "Reserve for subscriptions first"] },
      { name: "Pack in half the time", goal: "Packing an order takes a minute and a half.", target: "2027-02-20", course: "moves", work: ["Sort the packing list by shelf", "Print labels in the order of the boxes", "Pick four orders in one round", "Suggest the smallest box that fits", "Read a barcode with a phone", "Say which orders leave with the next van", "Mark fragile things on the list", "Show how long each step takes"] },
    ],
  },
  {
    name: "Platform", handle: "platform", repo: "platform",
    goals: [
      { name: "Quiet nights", goal: "Nobody is woken by something that a machine can repair.", target: "2027-03-01", course: "moves", work: ["Start again after a lost connection", "Try payments again without paying twice", "Group alerts that have one cause", "Free space before the disk is full", "Restart a worker that stopped answering", "Write down what was done at night", "Renew certificates a month early", "Move work away from a slow machine", "Stop alerting on planned work"] },
      { name: "Half the bill for servers", goal: "The same shop for half the money, by summer.", target: "2027-06-01", course: "begins", work: ["Find what runs and serves nobody", "Turn off test machines at night", "Keep pictures in cheaper storage", "Use smaller machines for reports", "Delete logs after thirty days", "Show each team what it spends"] },
    ],
  },
  {
    name: "App", handle: "app", repo: "app",
    goals: [
      { name: "The app works on a train", goal: "Everything but paying works without a connection.", target: "2027-02-10", course: "moves", work: ["Keep the last fifty teas on the phone", "Put things into the cart offline", "Send what was done once there is a connection", "Say clearly that there is no connection", "Settle two changes to one cart", "Load pictures only when they are seen", "Open the app in one second", "Keep someone signed in on a journey"] },
      { name: "Everyone can use it", goal: "The app can be used without seeing it, and with one hand.", target: "2027-01-31", course: "nearly", work: ["Name every button for a screen reader", "Make every button large enough for a thumb", "Let the text grow to twice its size", "Say changes aloud when they happen", "Use no color alone to say something", "Reach everything with a keyboard", "Leave out movement when asked to", "Describe every picture of a tea"] },
    ],
  },
  {
    name: "Money", handle: "money", repo: "warehouse",
    goals: [
      { name: "Books closed on the second day", goal: "The accounts of a month are done two days after it ends.", target: "2027-01-05", course: "waits", work: ["Match payments with orders by themselves", "Find payments that belong to nothing", "Split tax by country", "Send bills on the first of the month", "Book returns on the day they arrive", "Show what is still open", "Export for the accountant", "Round sums the way the law says"] },
      { name: "Gift cards that nobody can guess", goal: "No gift card is ever used by someone it was not given to.", target: "2027-02-15", course: "moves", work: ["Make numbers that cannot be guessed", "Slow down whoever tries many numbers", "Tell the giver when it was used", "Let a card be used in parts", "Take back a card that was lost", "Show what is left on a card", "Write to people before a card ends"] },
    ],
  },
  {
    name: "Care", handle: "care", repo: "app",
    goals: [
      { name: "An answer within the hour", goal: "Whoever writes to us has an answer within an hour, on weekends too.", target: "2027-01-25", course: "moves", work: ["Sort letters by what they are about", "Draft an answer with the order at hand", "Hand angry letters to a person", "Answer where is my parcel by itself", "Ask one question when something is missing", "Show who already answered", "Translate letters both ways", "Close what was settled", "Count what people write about most"] },
      { name: "Learn from what people say", goal: "What customers complain about twice becomes work.", target: "2027-04-01", course: "begins", work: ["Collect complaints from all channels", "Group what means the same", "Link complaints to tickets", "Tell people when it was repaired", "Show the ten most common", "Leave out names and addresses"] },
    ],
  },
  {
    name: "Suppliers", handle: "suppliers", repo: "platform",
    goals: [
      { name: "Order from forty growers without a spreadsheet", goal: "Every order to a grower starts in our own system.", target: "2027-02-28", course: "stuck", work: ["Read price lists in any form", "Keep one price for each month", "Ask three growers for an offer", "Warn when a price moves a lot", "Track a crate from port to shelf", "Check papers before a crate leaves", "Pay growers on the agreed day", "Write to growers in their language", "Rate growers by what arrived"] },
      { name: "Know where each tea comes from", goal: "Every packet says which garden it is from, and that is true.", target: "2027-05-15", course: "moves", work: ["Give each harvest a number", "Print the garden on the packet", "Keep the papers of each harvest", "Show the garden on a map", "Check that amounts add up", "Find all packets of one harvest", "Tell customers about a recall"] },
    ],
  },
];

/** Who answers for the agents of the teams, besides Sam. */
export const people = ["Ana Ruiz", "Priya Nair", "Tom Weber", "Lena Okafor", "Joris Maes"] as const;

/** Each team's agents by what they do. With those that Plumbline runs itself, more than 300 (QUAL-15). */
export const roles = [
  { role: "builder", count: 26, about: "Takes a ticket and opens a pull request" },
  { role: "reviewer", count: 7, about: "Reads pull requests of others" },
  { role: "helper", count: 4, about: "Keeps tickets, notes and documents in order" },
] as const;
