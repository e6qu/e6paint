#[path = "../crates/relay/src/access.rs"]
mod access;

use access::Role;

fn main() {
    let roles = [Role::Viewer, Role::Editor, Role::Admin, Role::Owner];
    for role in roles {
        assert_eq!(format!("{role:?}").to_lowercase(), role.wire());
        let effect = |allow| if allow { "Allow" } else { "Deny" };
        println!("{role:?}	Edit	{role:?}	{}", effect(role.can_edit()));
        for guest in roles {
            println!(
                "{role:?}	{guest:?}	{role:?}	{}",
                effect(role.can_invite(guest))
            );
        }
    }
}
