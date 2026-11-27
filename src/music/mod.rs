pub mod discord;
pub mod lastfm;

use tokio::process::Command;

const CREDENTIAL_VARIABLES: [&str; 4] = [
    "SPOTTY_LASTFM_KEY",
    "SPOTTY_LASTFM_SECRET",
    "SPOTTY_LASTFM_SESSION",
    "SPOTTY_LASTFM_USERNAME",
];

pub(crate) fn helper_command(program: &str) -> Command {
    let mut command = Command::new(program);
    for key in CREDENTIAL_VARIABLES {
        command.env_remove(key);
    }
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn children_receive_no_lastfm_credentials() {
        let command = helper_command("helper");
        for key in CREDENTIAL_VARIABLES {
            assert!(
                command
                    .as_std()
                    .get_envs()
                    .any(|(name, value)| name == key && value.is_none())
            );
        }
    }
}
