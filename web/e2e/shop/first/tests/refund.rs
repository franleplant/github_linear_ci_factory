use proptest::prelude::*;
use shop::receipt;
use shop::refund::{Order, Refused, refund};

#[test]
fn an_order_goes_back_once() {
    let mut order = Order { paid: 4200, refunded: 0 };
    assert_eq!(refund(&mut order, 4200), Ok(0));
    assert_eq!(refund(&mut order, 1), Err(Refused::MoreThanLeft(0)));
}

#[test]
fn a_part_goes_back_and_the_rest_stays() {
    let mut order = Order { paid: 4200, refunded: 0 };
    assert_eq!(refund(&mut order, 1500), Ok(2700));
    assert_eq!(refund(&mut order, 2701), Err(Refused::MoreThanLeft(2700)));
}

#[test]
fn the_receipt_says_how_much_went_back() {
    let order = Order { paid: 4200, refunded: 1500 };
    assert_eq!(receipt::lines(&order), ["Paid 42.00", "Refunded 15.00", "Kept 27.00"]);
}

proptest! {
    /// Any refunds in any order do in the code what the proved rule says.
    #[test]
    fn the_code_does_what_the_proved_rule_says(paid in 0u32..1000, asked in prop::collection::vec(0u32..400, 0..12)) {
        let mut order = Order { paid, refunded: 0 };
        let mut rule = 0u32;
        for amount in asked {
            let _ = refund(&mut order, amount);
            if amount > 0 && rule + amount <= paid {
                rule += amount;
            }
            prop_assert_eq!(order.refunded, rule);
        }
    }
}
