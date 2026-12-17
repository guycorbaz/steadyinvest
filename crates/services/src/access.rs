//! Who calls, and what each access level allows. Every command checks a named permission here.

use crate::{Member, Refusal};

/// In increasing order: each level allows what the levels before it allow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AccessLevel {
    ReadOnly,
    Studies,
    Administrator,
}

impl AccessLevel {
    pub const ALL: [Self; 3] = [Self::ReadOnly, Self::Studies, Self::Administrator];

    pub fn code(self) -> &'static str {
        match self {
            Self::ReadOnly => "read_only",
            Self::Studies => "studies",
            Self::Administrator => "administrator",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|l| l.code() == code)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Permission {
    /// A member's own settings, such as the language.
    OwnSettings,
}

impl Permission {
    /// The lowest level that holds this permission.
    fn needs(self) -> AccessLevel {
        match self {
            Self::OwnSettings => AccessLevel::ReadOnly,
        }
    }
}

/// Who asks for a command.
#[derive(Debug, Clone)]
pub enum Caller {
    Member(Member),
}

impl Caller {
    /// The member behind this call, if their level holds the permission.
    pub(crate) fn allowed(&self, permission: Permission) -> Result<&Member, Refusal> {
        let Self::Member(member) = self;
        if member.access_level >= permission.needs() {
            Ok(member)
        } else {
            Err(Refusal::NotAllowed)
        }
    }
}
