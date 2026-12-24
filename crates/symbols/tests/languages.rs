//! What is found in a small file of each language, written out by hand.

use symbols::{imports, mentions, symbols};

/// Each definition as `kind name from-to`.
fn found(path: &str, text: &str) -> Vec<String> {
    let line = |s: symbols::Symbol| format!("{:?} {} {}-{}", s.kind, s.full(), s.from, s.to);
    symbols(path, text).into_iter().map(line).collect()
}

#[test]
fn rust() {
    let text = "\
pub struct Wallet<T> {
    cents: T,
}
impl<T> Wallet<T> {
    /// Pays.
    pub fn pay(&mut self) {
        fn inner() {}
    }
}
impl fmt::Display for Wallet<u64> {
    fn fmt(&self) {}
}
pub trait Pays { const MOST: u8; fn pay(&self); }
enum Coin { Penny }
mod deep { pub static X: u8 = 1; }
type Id = u8;
macro_rules! pay { () => {} }
";
    assert_eq!(
        found("a.rs", text),
        [
            "Type Wallet 1-3",
            "Field Wallet.cents 2-2",
            "Method Wallet.pay 6-8",
            "Function Wallet.pay.inner 7-7",
            "Method Wallet.fmt 11-11",
            "Interface Pays 13-13",
            "Constant Pays.MOST 13-13",
            "Method Pays.pay 13-13",
            "Type Coin 14-14",
            "Constant Coin.Penny 14-14",
            "Module deep 15-15",
            "Constant deep.X 15-15",
            "Alias Id 16-16",
            "Macro pay 17-17",
        ]
    );
}

#[test]
fn typescript() {
    let text = "\
export interface Card { digits: string; check(): boolean }
export type Id = string;
export const LIMIT = 5;
export const pay = async (card: Card) => {
  const local = 1;
  return local;
};
export default class Wallet {
  private cents = 0;
  add(n: number) {}
}
function helper() {}
enum Coin { Penny }
namespace Deep { export function inside() {} }
";
    let expected = [
        "Interface Card 1-1",
        "Field Card.digits 1-1",
        "Method Card.check 1-1",
        "Alias Id 2-2",
        "Variable LIMIT 3-3",
        "Function pay 4-7",
        "Type Wallet 8-11",
        "Field Wallet.cents 9-9",
        "Method Wallet.add 10-10",
        "Function helper 12-12",
        "Type Coin 13-13",
        "Module Deep 14-14",
        "Function Deep.inside 14-14",
    ];
    assert_eq!(found("a.ts", text), expected);
    assert_eq!(found("a.tsx", "export function App() { return <b>hi</b>; }\n"), ["Function App 1-1"]);
    assert_eq!(found("a.js", "class A { x = 1; go() {} }\n"), ["Type A 1-1", "Field A.x 1-1", "Method A.go 1-1"]);
}

#[test]
fn python() {
    let text = "\
LIMIT = 5

@cached
def pay(card):
    local = 1
    def inner():
        pass

class Wallet(Base):
    cents = 0
    @property
    def total(self):
        return self.cents
";
    let expected = [
        "Variable LIMIT 1-1",
        "Function pay 3-7",
        "Function pay.inner 6-7",
        "Type Wallet 9-13",
        "Field Wallet.cents 10-10",
        "Method Wallet.total 11-13",
    ];
    assert_eq!(found("a.py", text), expected);
}

#[test]
fn go() {
    let text = "\
package pay
const Limit = 5
var count int
type Wallet struct { cents int }
type Payer interface { Pay() error }
func (w *Wallet) Pay() error {
	var local = 1
	return nil
}
func New() *Wallet { return nil }
";
    let expected = [
        "Constant Limit 2-2",
        "Variable count 3-3",
        "Type Wallet 4-4",
        "Field Wallet.cents 4-4",
        "Interface Payer 5-5",
        "Method Payer.Pay 5-5",
        "Method Wallet.Pay 6-9",
        "Function New 10-10",
    ];
    assert_eq!(found("a.go", text), expected);
}

#[test]
fn java() {
    let text = "\
package pay;
public class Wallet {
  private int cents = 0;
  public Wallet() {}
  @Override
  public void pay() { int local = 1; }
  enum Coin { PENNY }
}
interface Payer { void pay(); }
record Card(String digits) {}
";
    let expected = [
        "Type Wallet 2-8",
        "Field Wallet.cents 3-3",
        "Method Wallet.Wallet 4-4",
        "Method Wallet.pay 5-6",
        "Type Wallet.Coin 7-7",
        "Constant Wallet.Coin.PENNY 7-7",
        "Interface Payer 9-9",
        "Method Payer.pay 9-9",
        "Type Card 10-10",
    ];
    assert_eq!(found("Wallet.java", text), expected);
}

#[test]
fn lean() {
    let text = "\
/- theorem not_this : True
/- nor -/ def this
-/
namespace Pay.Core

/-- A wallet. -/
structure Wallet where
  cents : Nat

@[simp] theorem total_eq (w : Wallet) :
    w.cents = w.cents := by
  rfl

private noncomputable def Wallet.pay (w : Wallet) := w -- def no

section
abbrev Id := Nat
end

class Pays (α : Type) where
  pay : α

end Pay.Core
def outside := \"theorem x\"
";
    let expected = [
        "Type Pay.Core.Wallet 7-8",
        "Theorem Pay.Core.total_eq 10-12",
        "Function Pay.Core.Wallet.pay 14-14",
        "Alias Pay.Core.Id 17-17",
        "Interface Pay.Core.Pays 20-21",
        "Function outside 24-24",
    ];
    assert_eq!(found("a.lean", text), expected);
}

#[test]
fn names_are_found_in_code_and_not_in_what_is_said_about_it() {
    let places = |path: &str, text: &str| -> Vec<(u32, u32)> {
        mentions(path, text, "pay").into_iter().map(|m| (m.line, m.column)).collect()
    };
    assert_eq!(places("a.rs", "// pay\nfn pay() { w.pay(\"pay\"); payment(); }\n"), [(2, 3), (2, 13)]);
    assert_eq!(places("a.py", "# pay\ndef pay():\n    'é'; pay()\n"), [(2, 4), (3, 9)]);
    assert_eq!(places("a.ts", "/* pay */ pay({ pay: 1 }, `pay`);\n"), [(1, 10), (1, 16)]);
    assert_eq!(places("a.go", "package a\nfunc f() { pay(x.pay) }\n"), [(2, 11), (2, 17)]);
    assert_eq!(places("A.java", "class A { void pay() { this.pay(); } }\n"), [(1, 15), (1, 28)]);
    assert_eq!(places("a.lean", "-- pay\ndef pay := w.pay \"pay\" payment\n"), [(2, 4), (2, 13)]);
}

#[test]
fn a_name_can_be_written_with_what_it_is_inside_of() {
    let all = symbols("a.rs", "impl Wallet { fn pay() {} }\nfn pay() {}\nimpl BigWallet { fn pay() {} }\n");
    let lines = |w: &str| -> Vec<u32> { all.iter().filter(|s| s.is(w)).map(|s| s.line).collect() };
    assert_eq!(lines("pay"), [1, 2, 3]);
    assert_eq!(lines("Wallet::pay"), [1]);
    assert_eq!(lines("BigWallet.pay"), [3]);
}

#[test]
fn what_a_file_asks_for_from_elsewhere() {
    let found = |path: &str, text: &str| -> Vec<String> {
        imports(path, text).into_iter().map(|i| format!("{} {}", i.line, i.name)).collect()
    };
    let rust = "use a::{b::{self, C}, d as e};\nuse f::*;\n// use no::no;\nfn g() { h::i::<J>(k::L::new()); }\n";
    assert_eq!(found("a.rs", rust), ["1 a::b", "1 a::b::C", "1 a::d", "2 f", "4 h::i", "4 k::L::new"]);
    let web = "import x from './a';\nexport * from \"../b/c\";\nconst d = await import('e');\nrequire('./f');\nimport './a';\n";
    for path in ["a.ts", "a.tsx", "a.js"] {
        assert_eq!(found(path, web), ["1 ./a", "2 ../b/c", "3 e", "4 ./f"], "{path}");
    }
    let python = "import a.b, c as d\nfrom . import e\nfrom ..f.g import (h, i as j)\nfrom k import *\n";
    assert_eq!(found("a.py", python), ["1 a.b", "1 c", "2 .e", "3 ..f.g.h", "3 ..f.g.i", "4 k"]);
    let go = "package a\nimport \"b/c\"\nimport (\n d \"e/f\"\n)\n";
    assert_eq!(found("a.go", go), ["2 b/c", "4 e/f"]);
    let java = "import a.b.C;\nimport static a.D.e;\nimport f.g.*;\nclass H {}\n";
    assert_eq!(found("H.java", java), ["1 a.b.C", "2 a.D.e", "3 f.g"]);
    assert_eq!(found("a.lean", "/- import No -/\nimport A.B\nimport C\n"), ["2 A.B", "3 C"]);
}

proptest::proptest! {
    /// Files are read whatever is in them, also half-written ones.
    #[test]
    fn nothing_breaks_on_broken_code(cut in 0usize..400, junk in "[a-z{}()<>\"'/\\-\\n .:=é]{0,60}", which in 0usize..8) {
        let path = ["a.rs", "a.ts", "a.tsx", "a.js", "a.py", "a.go", "a.java", "a.lean"][which];
        let whole = include_str!("../src/lean.rs");
        let text = whole.chars().take(cut).collect::<String>() + &junk;
        let lines = text.lines().count().max(1) as u32;
        for s in symbols(path, &text) {
            proptest::prop_assert!(s.from <= s.line && s.line <= s.to && s.to <= lines + 1, "{s:?}");
        }
        mentions(path, &text, "a");
        for i in imports(path, &text) {
            proptest::prop_assert!(i.line >= 1 && i.line <= lines + 1, "{i:?}");
        }
    }
}
