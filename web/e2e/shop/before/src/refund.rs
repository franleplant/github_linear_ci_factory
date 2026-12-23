//! How much of an order can go back to the customer.

/// An order that was paid for. Amounts are in cents.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Order {
    pub paid: u32,
    pub refunded: u32,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Refused {
    NothingLeft,
}

/// Gives back everything that is left, and says how much that was.
pub fn refund(order: &mut Order) -> Result<u32, Refused> {
    let left = order.paid - order.refunded;
    if left == 0 {
        return Err(Refused::NothingLeft);
    }
    order.refunded = order.paid;
    Ok(left)
}

#[cfg(kani)]
mod proofs {
    use super::*;

    #[kani::proof]
    fn never_more_than_was_paid() {
        let mut order = Order { paid: kani::any(), refunded: kani::any() };
        kani::assume(order.refunded <= order.paid);
        let _ = refund(&mut order);
        assert!(order.refunded <= order.paid);
    }
}
