use proptest::prelude::*;
use shop::receipt;
use shop::refund::{Order, Refused, refund};

#[test]
fn an_order_goes_back_once() {
    let mut order = Order { paid: 4200, refunded: 0 };
    assert_eq!(refund(&mut order), Ok(4200));
    assert_eq!(refund(&mut order), Err(Refused::NothingLeft));
}

#[test]
fn a_free_order_has_nothing_to_give_back() {
    let mut order = Order { paid: 0, refunded: 0 };
    assert_eq!(refund(&mut order), Err(Refused::NothingLeft));
}

#[test]
fn the_receipt_says_that_it_was_refunded() {
    let order = Order { paid: 4200, refunded: 4200 };
    assert_eq!(receipt::lines(&order), ["Paid 42.00", "Refunded"]);
}

proptest! {
    #[test]
    fn what_goes_back_is_what_was_left(paid in 0u32..1_000_000) {
        let mut order = Order { paid, refunded: 0 };
        let back = refund(&mut order).unwrap_or(0);
        prop_assert_eq!(back, paid);
    }
}
