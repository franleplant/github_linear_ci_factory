//! The orders that clerks work on, several at a time.
use crate::refund::{Order, Refused, refund};
use std::collections::BTreeMap;
use std::sync::Mutex;

#[derive(Default)]
pub struct Till {
    orders: Mutex<BTreeMap<u64, Order>>,
}

impl Till {
    pub fn add(&self, id: u64, order: Order) {
        self.orders.lock().unwrap().insert(id, order);
    }

    pub fn order(&self, id: u64) -> Option<Order> {
        self.orders.lock().unwrap().get(&id).copied()
    }

    /// Gives a part of an order back. `None` if there is no such order.
    pub fn refund(&self, id: u64, amount: u32) -> Option<Result<u32, Refused>> {
        let mut order = self.order(id)?;
        let result = refund(&mut order, amount);
        if result.is_ok() {
            self.add(id, order);
        }
        Some(result)
    }
}
