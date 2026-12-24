//! What operations may use besides the log: the file store, for example.
//!
//! An operation has to give the same answer whenever it is repeated from the same position of the
//! log. So a service may only be asked for things named by a hash of their contents, whose answer
//! can never change, and may only be given things to keep under such a name. Keeping something and
//! then not committing leaves an unused file and nothing else. Work whose answer can change goes
//! through [`crate::outbox`].

use crate::op::Fault;
use crate::parsed::Parsed;
use std::any::{Any, TypeId, type_name};
use std::collections::BTreeMap;
use std::sync::Arc;

#[derive(Clone, Default)]
pub struct Services {
    all: BTreeMap<TypeId, Arc<dyn Any + Send + Sync>>,
    pub(crate) parsed: Parsed,
}

impl Services {
    pub(crate) fn add<S: Send + Sync + 'static>(&mut self, service: S) {
        self.all.insert(TypeId::of::<S>(), Arc::new(service));
    }
    pub(crate) fn get<S: Send + Sync + 'static>(&self) -> Result<&S, Fault> {
        self.all
            .get(&TypeId::of::<S>())
            .and_then(|s| s.downcast_ref())
            .ok_or_else(|| Fault::Broken(format!("this server was started without {}", type_name::<S>())))
    }
}
