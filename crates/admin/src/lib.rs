//! Running an organization: taking everything out again (ADM-8), what it uses and costs (ADM-3), and
//! what it allows at most (ADM-2). And all settings on one page (ADM-1).

/// Declares an operation with its name, its title, and one sentence about it.
macro_rules! operation {
    ($name:ident: $in:ty => $out:ty, $op:literal, $title:literal, $about:literal $(, $extra:ident)*) => {
        pub struct $name;
        impl Operation for $name {
            const NAME: &'static str = $op;
            const TITLE: &'static str = $title;
            const ABOUT: &'static str = $about;
            $(const $extra: bool = true;)*
            type In = $in;
            type Out = $out;
        }
    };
}

pub mod export;
pub mod hold;
pub mod moderation;
pub mod policy;
pub mod settings;
pub mod start;
pub mod status;
pub mod usage;

use kernel::Registry;

pub fn register(r: Registry) -> Registry {
    let r = export::register(r);
    let r = usage::register(r);
    let r = policy::register(r);
    let r = settings::register(r);
    let r = moderation::register(r);
    let r = hold::register(r);
    let r = start::register(r);
    r.query::<status::Get>()
}
