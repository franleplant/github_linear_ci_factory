//! What the customer reads.
use crate::refund::Order;

pub fn money(cents: u32) -> String {
    let mut digits = itoa::Buffer::new();
    format!("{}.{:02}", digits.format(cents / 100), cents % 100)
}

pub fn lines(order: &Order) -> Vec<String> {
    let mut out = vec![format!("Paid {}", money(order.paid))];
    if order.refunded > 0 {
        out.push(format!("Refunded {}", money(order.refunded)));
        out.push(format!("Kept {}", money(order.paid - order.refunded)));
    }
    out
}
