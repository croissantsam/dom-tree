//! Document type metadata.

/// Document type metadata from a doctype token.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Doctype {
    name: Box<str>,
    /// Both identifiers in one box, because most doctypes have neither and the
    /// two options would cost sixteen bytes on every node in the tree.
    ids: Option<Box<DoctypeIds>>,
}

/// The public and system identifiers of a doctype.
#[derive(Clone, Debug, PartialEq, Eq)]
struct DoctypeIds {
    public_id: Option<Box<str>>,
    system_id: Option<Box<str>>,
}

impl Doctype {
    /// Creates a doctype with a name and no identifiers.
    pub fn new(name: impl Into<Box<str>>) -> Self {
        Self {
            name: name.into(),
            ids: None,
        }
    }

    /// Creates a doctype with optional public and system identifiers.
    pub fn with_ids(
        name: impl Into<Box<str>>,
        public_id: Option<Box<str>>,
        system_id: Option<Box<str>>,
    ) -> Self {
        Self {
            name: name.into(),
            ids: if public_id.is_none() && system_id.is_none() {
                None
            } else {
                Some(Box::new(DoctypeIds {
                    public_id,
                    system_id,
                }))
            },
        }
    }

    /// Returns the doctype name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the public identifier, when present.
    pub fn public_id(&self) -> Option<&str> {
        self.ids.as_ref()?.public_id.as_deref()
    }

    /// Returns the system identifier, when present.
    pub fn system_id(&self) -> Option<&str> {
        self.ids.as_ref()?.system_id.as_deref()
    }
}
