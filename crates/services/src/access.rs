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
    /// Reading the studies and the watchlist.
    ReadStudies,
    /// Fetching a company from the provider, and the watchlist's changes.
    FollowSecurities,
    /// Creating and editing a study.
    EditStudies,
    /// Updating one security from the provider, from its watchlist line or by "Refresh price" in
    /// its study (E04-REQ-103, 105).
    UpdateSecurities,
    /// Buying, selling, deposits: the portfolio uses it.
    RecordTrades,
    ManageMembers,
    ManageMail,
    ManageBackups,
    /// The key of the data provider.
    ManageProvider,
    /// Ending another member's lock of a study (E03-REQ-61).
    EndLocks,
    /// Adding a note to a study, correcting one's own, withdrawing one's own concern
    /// (E03-REQ-106 to 110).
    WriteNotes,
    /// Withdrawing the concern of a closed account (E03-REQ-111).
    WithdrawConcernsOfClosedAccounts,
}

impl Permission {
    /// The lowest level that holds this permission.
    fn needs(self) -> AccessLevel {
        match self {
            Self::OwnSettings | Self::ReadStudies => AccessLevel::ReadOnly,
            Self::RecordTrades
            | Self::FollowSecurities
            | Self::EditStudies
            | Self::UpdateSecurities
            | Self::WriteNotes => AccessLevel::Studies,
            Self::ManageMembers
            | Self::ManageMail
            | Self::ManageBackups
            | Self::ManageProvider
            | Self::EndLocks
            | Self::WithdrawConcernsOfClosedAccounts => AccessLevel::Administrator,
        }
    }
}

/// Who asks for a command.
#[derive(Debug, Clone)]
pub enum Caller {
    Member(Member),
}

impl Caller {
    /// The member behind this call, if their level holds the permission. A temporary password opens
    /// only their own settings, where they replace it.
    pub(crate) fn allowed(&self, permission: Permission) -> Result<&Member, Refusal> {
        let Self::Member(member) = self;
        if member.must_change_password && permission != Permission::OwnSettings {
            Err(Refusal::PasswordChangeNeeded)
        } else if member.access_level >= permission.needs() {
            Ok(member)
        } else {
            Err(Refusal::NotAllowed)
        }
    }
}

impl Member {
    /// Whether this member's level holds the permission: for what a page offers them.
    pub(crate) fn may(&self, permission: Permission) -> bool {
        !self.must_change_password && self.access_level >= permission.needs()
            || permission == Permission::OwnSettings
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Language;

    fn may(access_level: AccessLevel, must_change_password: bool, p: Permission) -> bool {
        let member = Member {
            id: uuid::Uuid::nil(),
            name: "Anna".to_string(),
            access_level,
            language: Language::English,
            must_change_password,
            number_format: Default::default(),
            chart_axes: Default::default(),
        };
        let offered = member.may(p);
        let allowed = Caller::Member(member).allowed(p).is_ok();
        assert_eq!(offered, allowed, "{p:?}");
        allowed
    }

    /// E02-REQ-16
    #[test]
    fn each_level_holds_its_permissions() {
        use AccessLevel::{Administrator, ReadOnly, Studies};
        for (permission, levels) in [
            (Permission::OwnSettings, &AccessLevel::ALL[..]),
            (Permission::ReadStudies, &AccessLevel::ALL[..]),
            (Permission::RecordTrades, &[Studies, Administrator]),
            (Permission::FollowSecurities, &[Studies, Administrator]),
            (Permission::EditStudies, &[Studies, Administrator]),
            (Permission::UpdateSecurities, &[Studies, Administrator]),
            (Permission::ManageMembers, &[Administrator]),
            (Permission::ManageMail, &[Administrator]),
            (Permission::ManageBackups, &[Administrator]),
            (Permission::ManageProvider, &[Administrator]),
            (Permission::EndLocks, &[Administrator]),
            (Permission::WriteNotes, &[Studies, Administrator]),
            (
                Permission::WithdrawConcernsOfClosedAccounts,
                &[Administrator],
            ),
        ] {
            for level in [ReadOnly, Studies, Administrator] {
                assert_eq!(may(level, false, permission), levels.contains(&level));
                let own = permission == Permission::OwnSettings;
                assert_eq!(may(level, true, permission), own, "temporary password");
            }
        }
    }
}
