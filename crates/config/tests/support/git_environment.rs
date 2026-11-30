use std::process::Command;

pub(crate) fn clear_inherited_git_environment(command: &mut Command) {
    for (key, _) in std::env::vars_os() {
        if key
            .as_encoded_bytes()
            .get(..4)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case(b"GIT_"))
        {
            command.env_remove(key);
        }
    }
}
