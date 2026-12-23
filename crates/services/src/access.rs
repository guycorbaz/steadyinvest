//! Who calls, and what each access level allows. Every command checks a named permission here.

use crate::{Member, Refusal};
use uuid::Uuid;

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
    /// Every change of the portfolio: its bank accounts and every entry, their corrections and
    /// cancellations (epic 5 Notes, owner 2026-12-16 and 2026-12-22). Never a key's (INV-14).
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
    /// Keeping a section of a study folded: a preference of the reader, stored with their account.
    FoldSections,
    /// Creating and revoking the keys of the agents, and reading their requests (E07-REQ-21).
    ManageAgentKeys,
    /// An agent asks who it is (E07-REQ-20).
    KnowOneself,
    /// Adding a proposal (E07-REQ-11, 12). A key reads its own proposals with `ReadStudies`.
    Propose,
    /// Accepting or rejecting a proposal (E07-REQ-56, 60, 63): accepting a candidate follows a
    /// security, which needs the studies level. Never a key's (INV-13).
    DecideProposals,
    /// Reading the portfolio, amounts included (epic 5 Notes): every member. Never a key's: no
    /// key can be given portfolio access in this version (INV-14, E05-REQ-24).
    ReadPortfolio,
    /// Deleting a study completely (E03-REQ-206): the studies level, for a study of one's own that
    /// nobody validated; an administrator, any study. Never a key's (E03-REQ-214, INV-13).
    DeleteStudies,
    /// Reading the log of the administration: the deletions of studies (E03-REQ-211).
    ReadLog,
}

impl Permission {
    /// The lowest level that holds this permission.
    fn needs(self) -> AccessLevel {
        match self {
            Self::OwnSettings
            | Self::ReadStudies
            | Self::FoldSections
            | Self::KnowOneself
            | Self::ReadPortfolio => AccessLevel::ReadOnly,
            Self::RecordTrades
            | Self::FollowSecurities
            | Self::EditStudies
            | Self::UpdateSecurities
            | Self::WriteNotes
            | Self::Propose
            | Self::DecideProposals
            | Self::DeleteStudies => AccessLevel::Studies,
            Self::ManageMembers
            | Self::ManageMail
            | Self::ManageBackups
            | Self::ManageProvider
            | Self::EndLocks
            | Self::ManageAgentKeys
            | Self::WithdrawConcernsOfClosedAccounts
            | Self::ReadLog => AccessLevel::Administrator,
        }
    }

    /// E07-REQ-11, INV-13 — what a key may do at most, whatever its member's level: read and
    /// propose. Each permission is named here, so that a new one is decided on purpose.
    pub(crate) fn open_to_agents(self) -> bool {
        match self {
            Self::ReadStudies | Self::KnowOneself | Self::Propose => true,
            Self::OwnSettings
            | Self::FoldSections
            | Self::FollowSecurities
            | Self::EditStudies
            | Self::UpdateSecurities
            | Self::RecordTrades
            | Self::ManageMembers
            | Self::ManageMail
            | Self::ManageBackups
            | Self::ManageProvider
            | Self::ManageAgentKeys
            | Self::EndLocks
            | Self::WriteNotes
            | Self::WithdrawConcernsOfClosedAccounts
            | Self::DecideProposals
            | Self::ReadPortfolio
            | Self::DeleteStudies
            | Self::ReadLog => false,
        }
    }
}

/// An agent that proved its key. The value of the key is not here.
#[derive(Debug, Clone)]
pub struct Agent {
    pub key: Uuid,
    pub name: String,
    /// As they are at the moment of the request (E07-REQ-09).
    pub member: Member,
}

/// Who asks for a command.
#[derive(Debug, Clone)]
pub enum Caller {
    /// Signed in on the web application.
    Member(Member),
    /// Connected with a key that is tied to a member.
    Agent(Agent),
}

impl Caller {
    /// The member signed in, or the one that the agent's key is tied to.
    pub fn member(&self) -> &Member {
        match self {
            Self::Member(member) => member,
            Self::Agent(agent) => &agent.member,
        }
    }

    /// The member behind this call, if their level holds the permission. A temporary password opens
    /// only their own settings, where they replace it. A key holds what its member holds, among
    /// what is open to agents.
    pub(crate) fn allowed(&self, permission: Permission) -> Result<&Member, Refusal> {
        if matches!(self, Self::Agent(_)) && !permission.open_to_agents() {
            return Err(Refusal::NotAllowed);
        }
        let member = self.member();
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

    fn anna(access_level: AccessLevel, must_change_password: bool) -> Member {
        Member {
            id: Uuid::nil(),
            name: "Anna".to_string(),
            access_level,
            language: Language::English,
            must_change_password,
            number_format: Default::default(),
            chart_axes: Default::default(),
        }
    }

    fn may(access_level: AccessLevel, must_change_password: bool, p: Permission) -> bool {
        let member = anna(access_level, must_change_password);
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
            (Permission::ManageAgentKeys, &[Administrator]),
            (Permission::FoldSections, &AccessLevel::ALL[..]),
            (Permission::KnowOneself, &AccessLevel::ALL[..]),
            (Permission::Propose, &[Studies, Administrator]),
            (Permission::DecideProposals, &[Studies, Administrator]),
            (Permission::WriteNotes, &[Studies, Administrator]),
            (Permission::ReadPortfolio, &AccessLevel::ALL[..]),
            (Permission::DeleteStudies, &[Studies, Administrator]),
            (Permission::ReadLog, &[Administrator]),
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

    /// Every permission, read from the source: a new one cannot be missing here.
    fn every_permission() -> Vec<Permission> {
        use Permission::*;
        let all = vec![
            OwnSettings,
            ReadStudies,
            FollowSecurities,
            EditStudies,
            UpdateSecurities,
            RecordTrades,
            ManageMembers,
            ManageMail,
            ManageBackups,
            ManageProvider,
            EndLocks,
            WriteNotes,
            WithdrawConcernsOfClosedAccounts,
            FoldSections,
            ManageAgentKeys,
            KnowOneself,
            Propose,
            DecideProposals,
            ReadPortfolio,
            DeleteStudies,
            ReadLog,
        ];
        let (_, body) = include_str!("access.rs")
            .split_once("pub enum Permission {")
            .unwrap();
        let (body, _) = body.split_once("\n}").unwrap();
        let named: Vec<&str> = body
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with("//"))
            .collect();
        let listed: Vec<String> = all.iter().map(|p| format!("{p:?},")).collect();
        assert_eq!(listed, named);
        all
    }

    /// E07-REQ-11, 12, INV-13 — over every permission: a key reads, proposes and knows itself,
    /// whatever its member's level, and never more than its member may.
    #[test]
    fn a_key_only_reads_and_proposes() {
        use AccessLevel::{Administrator, ReadOnly, Studies};
        for (level, open) in [
            (ReadOnly, &["ReadStudies", "KnowOneself"][..]),
            (Studies, &["ReadStudies", "KnowOneself", "Propose"]),
            (Administrator, &["ReadStudies", "KnowOneself", "Propose"]),
        ] {
            for permission in every_permission() {
                for temporary in [false, true] {
                    let agent = Caller::Agent(Agent {
                        key: Uuid::nil(),
                        name: "Claude laptop".to_string(),
                        member: anna(level, temporary),
                    });
                    let allowed = agent.allowed(permission);
                    let expected = !temporary && open.contains(&&*format!("{permission:?}"));
                    assert_eq!(allowed.is_ok(), expected, "{level:?} {permission:?}");
                    if !temporary && !expected {
                        assert!(
                            matches!(allowed, Err(Refusal::NotAllowed)),
                            "{permission:?}"
                        );
                    }
                }
            }
        }
    }
}
