//! What the customer reads.
use crate::refund::Order;

pub fn money(cents: u32) -> String {
    format!("{}.{:02}", cents / 100, cents % 100)
}

pub fn lines(order: &Order) -> Vec<String> {
    let mut out = vec![format!("Paid {}", money(order.paid))];
    if order.refunded > 0 {
        out.push("Refunded".into());
    }
    out
}
