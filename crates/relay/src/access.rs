//! Room permissions applied after the relay authenticates a credential.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Role {
    Viewer,
    Editor,
    Admin,
    Owner,
}

impl Role {
    pub(crate) fn wire(self) -> &'static str {
        match self {
            Self::Viewer => "viewer",
            Self::Editor => "editor",
            Self::Admin => "admin",
            Self::Owner => "owner",
        }
    }

    pub(crate) fn can_edit(self) -> bool {
        self != Self::Viewer
    }

    pub(crate) fn can_invite(self, guest: Self) -> bool {
        match guest {
            Self::Viewer | Self::Editor => matches!(self, Self::Admin | Self::Owner),
            Self::Admin => self == Self::Owner,
            Self::Owner => false,
        }
    }
}
