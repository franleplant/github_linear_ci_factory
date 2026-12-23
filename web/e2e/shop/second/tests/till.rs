use shop::refund::Order;
use shop::till::Till;
use std::collections::BTreeSet;
use std::sync::Barrier;

const PAID: u32 = 6;

/// What `spec/Till.tla` can reach when each clerk asks once: how much each was given.
fn reachable(asked: [u32; 3]) -> BTreeSet<[u32; 3]> {
    let mut found = BTreeSet::new();
    for order in [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]] {
        let mut given = [0; 3];
        for clerk in order {
            if given.iter().sum::<u32>() + asked[clerk] <= PAID {
                given[clerk] = asked[clerk];
            }
        }
        found.insert(given);
    }
    found
}

/// Three clerks press at the same moment. What the till gives them is something the model can reach.
#[test]
fn the_till_does_only_what_the_model_can() {
    for round in 0..500 {
        for asked in [[1, 2, 3], [3, 3, 3], [2, 3, 2], [3, 1, 3]] {
            let till = Till::default();
            till.add(round, Order { paid: PAID, refunded: 0 });
            let ready = Barrier::new(3);
            let given = std::thread::scope(|scope| {
                asked
                    .map(|amount| {
                        let (till, ready) = (&till, &ready);
                        scope.spawn(move || {
                            ready.wait();
                            till.refund(round, amount).unwrap().map_or(0, |_| amount)
                        })
                    })
                    .map(|clerk| clerk.join().unwrap())
            });
            assert!(reachable(asked).contains(&given), "asked {asked:?}, given {given:?}");
            assert_eq!(till.order(round).unwrap().refunded, given.iter().sum::<u32>());
        }
    }
}
