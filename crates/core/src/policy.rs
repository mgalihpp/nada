//! Ownership and visibility rules. Every write goes through `require_owner_or_admin`, and every
//! read of a track or playlist through `can_view`, so a new endpoint cannot forget the check.

use api_types::{Role, UserId, Visibility};

use crate::error::{AppError, AppResult};

/// The authenticated caller, as resolved by the server's `AuthUser` extractor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Actor {
    pub id: UserId,
    pub role: Role,
}

impl Actor {
    pub fn is_admin(&self) -> bool {
        self.role == Role::Admin
    }
}

/// Anything with an owner: tracks (uploader), playlists, upload sessions.
pub trait Owned {
    fn owner_id(&self) -> UserId;
}

pub fn require_owner_or_admin(resource: &impl Owned, actor: &Actor) -> AppResult<()> {
    if resource.owner_id() == actor.id || actor.is_admin() {
        Ok(())
    } else {
        Err(AppError::Forbidden("Kamu bukan pemilik data ini"))
    }
}

pub fn require_owner(resource: &impl Owned, actor: &Actor) -> AppResult<()> {
    if resource.owner_id() == actor.id {
        Ok(())
    } else {
        Err(AppError::Forbidden("Kamu bukan pemilik data ini"))
    }
}

pub fn require_admin(actor: &Actor) -> AppResult<()> {
    if actor.is_admin() { Ok(()) } else { Err(AppError::Forbidden("Khusus admin")) }
}

/// Direct access (by id or link): public and unlisted are visible, private only to its owner.
/// Hidden content is visible to its owner and admins only.
pub fn can_view(owner: UserId, visibility: Visibility, hidden: bool, actor: &Actor) -> bool {
    if actor.id == owner || actor.is_admin() {
        return true;
    }
    !hidden && matches!(visibility, Visibility::Public | Visibility::Unlisted)
}

/// Listings (search, home, profiles, charts) never surface unlisted or private items of others.
pub fn is_listed_for(owner: UserId, visibility: Visibility, hidden: bool, actor: &Actor) -> bool {
    actor.id == owner || (!hidden && visibility == Visibility::Public)
}

/// SQL predicate used by every listing query. `$me` is the caller's id parameter index.
pub fn listed_sql(alias: &str, me_param: usize) -> String {
    format!("(({alias}.visibility = 'public' AND NOT {alias}.hidden) OR {alias}.uploader_id = ${me_param})")
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    struct Thing(UserId);
    impl Owned for Thing {
        fn owner_id(&self) -> UserId { self.0 }
    }

    fn actor(role: Role) -> Actor {
        Actor { id: UserId(Uuid::now_v7()), role }
    }

    #[test]
    fn owner_and_admin_pass_others_fail() {
        let owner = actor(Role::User);
        let thing = Thing(owner.id);
        assert!(require_owner_or_admin(&thing, &owner).is_ok());
        assert!(require_owner_or_admin(&thing, &actor(Role::Admin)).is_ok());
        assert!(matches!(require_owner_or_admin(&thing, &actor(Role::User)), Err(AppError::Forbidden(_))));
    }

    #[test]
    fn private_is_owner_only() {
        let owner = actor(Role::User);
        let other = actor(Role::User);
        assert!(can_view(owner.id, Visibility::Private, false, &owner));
        assert!(!can_view(owner.id, Visibility::Private, false, &other));
        assert!(can_view(owner.id, Visibility::Unlisted, false, &other));
        assert!(!is_listed_for(owner.id, Visibility::Unlisted, false, &other));
        assert!(!can_view(owner.id, Visibility::Public, true, &other));
    }
}
