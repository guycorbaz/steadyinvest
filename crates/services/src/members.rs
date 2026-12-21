//! What an administrator does to the accounts of the group.

use crate::accounts::checked_name;
use crate::secret::{hash_password, in_groups, random_text};
use crate::{AccessLevel, Caller, Language, Member, Permission, Refusal, Services};
use steadyinvest_store::{Change, NewMember};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct ListedMember {
    pub member: Member,
    pub closed: bool,
}

/// A temporary password is shown once, to whoever asked for it. The database holds only its hash.
#[derive(Debug)]
pub struct NewAccount {
    pub member: Member,
    pub temporary_password: String,
}

pub(crate) fn outcome(change: Change) -> Result<(), Refusal> {
    match change {
        Change::Done => Ok(()),
        Change::Unknown => Err(Refusal::UnknownMember),
        Change::LastAdministrator => Err(Refusal::LastAdministrator),
        Change::NotAllowed => Err(Refusal::NotAllowed),
        Change::NameTaken => Err(Refusal::NameTaken),
    }
}

impl Services {
    async fn temporary_password(&self) -> Result<(String, String), Refusal> {
        let code = random_text()?;
        let password = in_groups(&code);
        let hash = self
            .password_work(None, move || hash_password(&code))
            .await??;
        Ok((password, hash))
    }

    pub async fn members(&self, caller: &Caller) -> Result<Vec<ListedMember>, Refusal> {
        caller.allowed(Permission::ManageMembers)?;
        self.listed_members().await
    }

    async fn listed_members(&self) -> Result<Vec<ListedMember>, Refusal> {
        let members = self.store.members().await?;
        members
            .into_iter()
            .map(|(member, closed_at)| {
                Ok(ListedMember {
                    member: member.try_into()?,
                    closed: closed_at.is_some(),
                })
            })
            .collect()
    }

    pub async fn create_member(
        &self,
        caller: &Caller,
        name: &str,
        access_level: AccessLevel,
    ) -> Result<NewAccount, Refusal> {
        let author = caller.allowed(Permission::ManageMembers)?.id;
        let (name, name_key) = checked_name(name)?;
        let (temporary_password, password_hash) = self.temporary_password().await?;
        let member = Member {
            id: Uuid::now_v7(),
            name: name.clone(),
            access_level,
            language: Language::English,
            must_change_password: true,
            number_format: Default::default(),
            chart_axes: Default::default(),
        };
        let new = NewMember {
            id: member.id,
            name,
            name_key,
            password_hash,
            access_level: access_level.code(),
            language: member.language.code(),
        };
        let now = self.clock.now();
        outcome(self.store.add_member(&new, author, now).await?)?;
        Ok(NewAccount {
            member,
            temporary_password,
        })
    }

    pub async fn set_access_level(
        &self,
        caller: &Caller,
        member: Uuid,
        access_level: AccessLevel,
    ) -> Result<(), Refusal> {
        let author = caller.allowed(Permission::ManageMembers)?.id;
        let now = self.clock.now();
        outcome(
            self.store
                .set_access_level(member, access_level.code(), author, now)
                .await?,
        )
    }

    pub async fn close_member(&self, caller: &Caller, member: Uuid) -> Result<(), Refusal> {
        let author = caller.allowed(Permission::ManageMembers)?.id;
        let now = self.clock.now();
        outcome(self.store.close_member(member, author, now).await?)
    }

    /// Give a member who lost their password a temporary one.
    pub async fn reset_password(&self, caller: &Caller, member: Uuid) -> Result<String, Refusal> {
        let author = caller.allowed(Permission::ManageMembers)?.id;
        self.give_temporary_password(member, Some(author)).await
    }

    async fn give_temporary_password(
        &self,
        member: Uuid,
        author: Option<Uuid>,
    ) -> Result<String, Refusal> {
        let (password, hash) = self.temporary_password().await?;
        let now = self.clock.now();
        outcome(
            self.store
                .reset_password(member, &hash, author, now)
                .await?,
        )?;
        Ok(password)
    }

    /// For the command on the machine only: whoever may run it holds the installation already.
    pub async fn reset_administrator(&self, name: &str) -> Result<String, Refusal> {
        let (_, key) = checked_name(name)?;
        let mut found = self.administrators().await?.into_iter();
        let member = found
            .find(|m| m.name.to_lowercase() == key)
            .ok_or(Refusal::UnknownMember)?;
        self.give_temporary_password(member.id, None).await
    }

    /// For the command on the machine only: the open accounts it can help.
    pub async fn administrators(&self) -> Result<Vec<Member>, Refusal> {
        let listed = self.listed_members().await?.into_iter();
        Ok(listed
            .filter(|l| !l.closed && l.member.access_level == AccessLevel::Administrator)
            .map(|l| l.member)
            .collect())
    }
}
