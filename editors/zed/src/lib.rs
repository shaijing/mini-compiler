use zed_extension_api as zed;

struct Mini;

impl zed::Extension for Mini {
    fn new() -> Self {
        Self
    }

    fn language_server_command(
        &mut self,
        _: &zed::LanguageServerId,
        worktree: &zed::Worktree,
    ) -> zed::Result<zed::Command> {
        let command = worktree.which("mini-lsp").ok_or_else(|| {
            "mini-lsp not found on PATH. Run cargo install --path crates/compiler-lsp from the Mini repository.".to_string()
        })?;
        Ok(zed::Command {
            command,
            args: vec![],
            env: vec![],
        })
    }
}

zed::register_extension!(Mini);
