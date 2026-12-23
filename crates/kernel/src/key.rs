//! Keys that sort the way their parts do, so a prefix of the parts is a prefix of the bytes.

pub trait KeyPart {
    fn encode(&self, out: &mut Vec<u8>);
}

impl KeyPart for str {
    fn encode(&self, out: &mut Vec<u8>) {
        for b in self.bytes() {
            out.push(b);
            if b == 0 {
                out.push(0xff);
            }
        }
        out.extend([0, 1]);
    }
}
impl KeyPart for String {
    fn encode(&self, out: &mut Vec<u8>) {
        self.as_str().encode(out);
    }
}
impl KeyPart for u64 {
    fn encode(&self, out: &mut Vec<u8>) {
        out.extend(self.to_be_bytes());
    }
}
impl KeyPart for bool {
    fn encode(&self, out: &mut Vec<u8>) {
        out.push(u8::from(*self));
    }
}
impl<T: KeyPart + ?Sized> KeyPart for &T {
    fn encode(&self, out: &mut Vec<u8>) {
        (**self).encode(out);
    }
}
impl KeyPart for () {
    fn encode(&self, _: &mut Vec<u8>) {}
}
macro_rules! tuple {
    ($($t:ident $i:tt),+) => {
        impl<$($t: KeyPart),+> KeyPart for ($($t,)+) {
            fn encode(&self, out: &mut Vec<u8>) { $(self.$i.encode(out);)+ }
        }
    };
}
tuple!(A 0);
tuple!(A 0, B 1);
tuple!(A 0, B 1, C 2);
tuple!(A 0, B 1, C 2, D 3);
tuple!(A 0, B 1, C 2, D 3, E 4);

pub fn encode(part: &(impl KeyPart + ?Sized)) -> Vec<u8> {
    let mut out = Vec::new();
    part.encode(&mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn bytes_sort_like_parts(a: (String, u64, String), b: (String, u64, String)) {
            prop_assert_eq!(encode(&a).cmp(&encode(&b)), a.cmp(&b));
        }
        #[test]
        fn no_key_is_a_prefix_of_another(a: (String, String), b: (String, String)) {
            prop_assume!(a != b);
            prop_assert!(!encode(&b).starts_with(&encode(&a)));
        }
    }
}
