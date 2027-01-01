#!/bin/bash
# Checks that the security fixes of this fork are still in the code. Each has a line that it cannot do
# without, and a test that runs with the others. If upstream solved something in another way, look at
# it, then change the line here.
set -euo pipefail
lost=0
has() { grep -qF -- "$2" "$1" 2> /dev/null || { echo "LOST in $1: $3"; lost=1; }; }

has src/git.rs '"protocol.allow=never"' 'Git only talks to HTTPS and SSH servers'
has src/git.rs '["remotes", "branches"]' 'old kinds of Git remotes are refused'
has src/git.rs 'fn rejects_unsafe_protocols_and_legacy_remote_files' 'the test for that'
has src/preamble.rs 'How { format: Some(folder), shared, partial: false }' 'shared documents start no programs in the second run'
has src/app/compiling.rs 'is_some_and(|p| p.shared)' 'the same after the session has ended'
has src/view/tests/sharing.rs 'fn ending_a_session_keeps_shell_escape_off' 'the test for that'
has src/packages.rs 'let options = vec!["--verify-repo=all"' 'signatures of LaTeX packages'
has src/packages.rs 'let success = success && verified(&output, archive);' 'tlmgr does not stop by itself if a key is unknown'
has src/packages.rs 'fn only_trusts_servers_with_the_right_signature' 'the test for that'
has .github/workflows/build.yml 'archive/tlgpg.windows.tar.xz' 'GnuPG in the packages, or no signature can be checked'
has src/compile/bibliography.rs 'let src = safe_file_in(project, name)?;' 'sources only from inside the project'
has src/compile/bibliography.rs 'fn plain_names_and_inputs_stay_inside_project' 'the test for that'
has .github/workflows/build.yml '--verify-repo=all' 'signatures of the TeX in the packages'
has src/compile/folder.rs 'self.lua && !self.shared' 'shared documents never use LuaLaTeX'
has src/compile/tex.rs '"-no-shell-escape", "-no-socket"' 'LuaLaTeX starts no programs'
has src/compile/tests/programs.rs 'fn uses_lualatex_only_for_trusted_projects' 'the test for that'
has Cargo.toml 'repository = "https://github.com/yahiahamdaoui/rustyteX"' 'updates come from this fork'
has .github/workflows/build.yml 'needs: [check, windows-new-user]' 'releases are only for Windows'
[ $lost = 0 ] && echo 'All patches are there.'
exit $lost
