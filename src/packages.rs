// Finds out which LaTeX package a document needs but does not have, and installs it with the
// package manager of the TeX installation.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use crate::compile::{personal_fonts, personal_tree, quiet_command, tex_command, tex_path};

const TIMEOUT: Duration = Duration::from_secs(900);
/// Packages for older versions of TeX Live, which the normal servers stop offering every spring.
const ARCHIVE: &str = "https://ftp.math.utah.edu/pub/tex/historic/systems/texlive";
/// Direct HTTPS mirrors tried in order when the first server does not answer.
const MIRRORS: [&str; 3] = [
    "https://ftp.fau.de/ctan/systems/texlive/tlnet",
    "https://mirrors.mit.edu/CTAN/systems/texlive/tlnet",
    "https://ctan.math.illinois.edu/systems/texlive/tlnet",
];

/// Stands for the program that `biblatex` needs, which is not a file that TeX reads.
const BIBER: &str = "biber";

fn between<'a>(text: &'a str, before: &str, after: &str) -> Option<&'a str> {
    let rest = &text[text.find(before)? + before.len()..];
    Some(&rest[..rest.find(after)?])
}

/// The first file in the log that a LaTeX package could provide, such as `lettrine.sty`.
pub fn missing(log: &str) -> Option<String> {
    let in_line = |line: &str| {
        let named = |name: &str, extension: &str| format!("{}{extension}", name.trim());
        if let Some(file) = between(line, "LaTeX Error: File `", "' not found") {
            // Other files ending in .tex are parts of the document.
            return Some(file.to_owned()).filter(|f| !f.ends_with(".tex") || f.ends_with(".code.tex"));
        }
        if let Some(file) = between(line, ": I can't find file `", "'") {
            // A package looks for a part of another one. Files of the project start with "./".
            return (!line.starts_with("./")).then(|| file.to_owned());
        }
        if let Some(font) = between(line, "! Font file `", "' not found") {
            return Some(font.to_owned());
        }
        if let Some(language) = between(line, "Package babel Error: Unknown option '", "'") {
            return Some(named(language, ".ldf"));
        }
        if let Some(style) = between(line, "Package biblatex Error: Style '", "' not found") {
            return Some(named(style, ".bbx"));
        }
        if let Some(library) = between(line, "I did not find the tikz library '", "'") {
            return Some(format!("tikzlibrary{library}.code.tex"));
        }
        if let Some(style) = line.strip_prefix("I couldn't open style file ") {
            return Some(style.trim().to_owned());
        }
        if line.contains("not loadable: Metric (TFM)") {
            let font = line.split_once('=')?.1.split_whitespace().next()?;
            return Some(named(font, ".tfm"));
        }
        line.starts_with("Could not run biber").then(|| BIBER.to_owned())
    };
    log.lines().filter_map(in_line).find(|file| is_package_file(file))
}

/// Files of the document itself, such as chapters and pictures, are not in any package.
/// The name is passed to other programs, so only harmless characters are allowed.
fn is_package_file(name: &str) -> bool {
    const KINDS: [&str; 13] = [".pfb", ".sty", ".cls", ".def", ".clo", ".cfg", ".ldf", ".fd", ".bst", ".bbx", ".cbx", ".tfm", ".tex"];
    let harmless = |c: char| c.is_ascii_alphanumeric() || "-_.+".contains(c);
    let kind = name == BIBER || KINDS.iter().any(|k| name.len() > k.len() && name.ends_with(k));
    kind && name.len() < 100 && name.starts_with(|c: char| c.is_ascii_alphanumeric()) && name.chars().all(harmless)
}

/// The name shown to the user.
pub fn title(file: &str) -> &str {
    [".sty", ".cls", ".code.tex", ".tex"].iter().find_map(|kind| file.strip_suffix(kind)).unwrap_or(file)
}

#[derive(Clone, Debug, PartialEq)]
pub enum Installer {
    /// The package manager of TeX Live and TinyTeX.
    Tlmgr(PathBuf),
    /// The package manager of MiKTeX.
    Mpm(PathBuf),
    /// Fedora's package manager, which also manages Fedora's TeX Live.
    Dnf,
}

pub fn installer(texbin: &Path) -> Option<Installer> {
    let tlmgr = texbin.join(if cfg!(windows) { "tlmgr.bat" } else { "tlmgr" });
    // Fedora's own TeX cannot be changed with its tlmgr. It is in /usr/bin, to which /usr/sbin and
    // /bin may be links.
    let folder = fs::canonicalize(texbin).unwrap_or_else(|_| texbin.to_owned());
    let system = ["/usr/bin", "/usr/sbin", "/bin"].iter().any(|dir| folder == Path::new(dir));
    if !system && tlmgr.is_file() {
        return Some(Installer::Tlmgr(tlmgr));
    }
    let mpm = texbin.join(if cfg!(windows) { "mpm.exe" } else { "mpm" });
    if mpm.is_file() {
        return Some(Installer::Mpm(mpm));
    }
    if cfg!(target_os = "macos") && fs::canonicalize(texbin.join("xelatex")).is_ok_and(|p| p.to_string_lossy().contains("MiKTeX")) {
        let app_mpm = Path::new("/Applications/MiKTeX Console.app/Contents/bin/mpm");
        if app_mpm.is_file() {
            return Some(Installer::Mpm(app_mpm.to_path_buf()));
        }
    }
    has_dnf().then_some(Installer::Dnf)
}

pub fn has_dnf() -> bool {
    cfg!(target_os = "linux") && Path::new("/usr/bin/dnf").exists()
}

fn has_curl() -> bool {
    let sys_curl = if cfg!(windows) {
        std::env::var_os("SystemRoot").is_some_and(|r| PathBuf::from(r).join("System32/curl.exe").is_file())
    } else {
        Path::new("/usr/bin/curl").is_file()
    };
    sys_curl
        || std::env::var_os("PATH").is_some_and(|p| {
            std::env::split_paths(&p).filter(|d| d.is_absolute()).any(|d| d.join(format!("curl{}", std::env::consts::EXE_SUFFIX)).is_file())
        })
}

fn macos_gpg(texbin: &Path) -> Option<PathBuf> {
    if !cfg!(target_os = "macos") || std::env::var_os("TL_GNUPG").is_some() {
        return None;
    }
    let in_path = std::env::var_os("PATH").is_some_and(|p| {
        std::env::split_paths(&p).filter(|d| d.is_absolute()).any(|d| d.join("gpg").is_file() || d.join("gpg2").is_file())
    });
    if in_path {
        return None;
    }
    let real = fs::canonicalize(texbin).unwrap_or_else(|_| texbin.to_path_buf());
    let shipped = real.parent().and_then(Path::parent).map(|root| root.join("tlpkg/installer/gpg")).is_some_and(|dir| {
        ["gpg.universal-darwin", "gpg.x86_64-darwin", "gpg.x86_64-darwinlegacy", "gpg.arm64-darwin"]
            .iter()
            .any(|name| dir.join(name).is_file())
    });
    if shipped {
        return None;
    }
    ["/opt/homebrew/bin/gpg", "/usr/local/bin/gpg", "/usr/local/MacGPG2/bin/gpg", "/run/current-system/sw/bin/gpg"]
        .into_iter()
        .map(PathBuf::from)
        .find(|p| p.is_file())
}

/// The GnuPG that ships with the app, in the folder where TeX Live also looks for it.
fn shipped_gpg(texbin: &Path) -> Option<PathBuf> {
    let folder = texbin.parent()?.parent()?.join("tlpkg/installer/gpg");
    (cfg!(windows) && folder.join("gpg.exe").is_file()).then_some(folder)
}

/// Runs a program to its end. Returns its output, and whether it succeeded.
fn run(program: &Path, args: &[&str], texbin: Option<&Path>) -> Result<(bool, String), String> {
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let log_path = std::env::temp_dir().join(format!("rustytex-install-{}-{stamp}.log", std::process::id()));
    let start = || {
        let out = File::create(&log_path)?;
        let err = out.try_clone()?;
        let mut command = match texbin {
            Some(texbin) => tex_command(program, texbin),
            None => quiet_command(program),
        };
        if let Some(tree) = personal_tree() {
            // Where tlmgr puts packages if the TeX folder is read-only.
            command.env("TEXMFHOME", tree.display().to_string().replace('\\', "/"));
        }
        if let Some(texbin) = texbin {
            // Never let tlmgr fall back to wget, which does not verify server identity in some builds.
            command.env("TEXLIVE_DOWNLOADER", "curl");
            if let Some(gpg) = macos_gpg(texbin) {
                command.env("TL_GNUPG", gpg);
            }
            if let Some(folder) = shipped_gpg(texbin) {
                // Before all others, because the one of Git for Windows cannot read the keys of TeX.
                let path = tex_path(texbin);
                if let Ok(path) = std::env::join_paths(std::iter::once(folder).chain(std::env::split_paths(&path))) {
                    command.env("PATH", path).env_remove("TL_GNUPG");
                }
            }
        }
        if let Some(fonts) = personal_fonts().filter(|_| args.contains(&"--usermode")) {
            let fonts = fonts.display().to_string().replace('\\', "/");
            command.env("TEXMFVAR", &fonts).env("TEXMFCONFIG", &fonts);
        }
        command.args(args).env("LC_ALL", "C").stdin(Stdio::null()).stdout(out).stderr(err).spawn()
    };
    let mut child =
        start().map_err(|e| t!("Could not start {program}: {reason}.", program = program.display(), reason = crate::store::reason(&e)))?;
    let started = Instant::now();
    let success = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.success(),
            Ok(None) if started.elapsed() < TIMEOUT => std::thread::sleep(Duration::from_millis(50)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break false;
            }
        }
    };
    let output = fs::read(&log_path).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let _ = fs::remove_file(&log_path);
    Ok((success, output))
}

/// The package in the output of `tlmgr search --global --file` that has the file.
fn package_with(output: &str, file: &str) -> Option<String> {
    let mut package = "";
    let mut found: Vec<&str> = Vec::new();
    for line in output.lines() {
        if let Some(path) = line.strip_prefix(['\t', ' ']) {
            let path = path.trim();
            let used = !path.contains("/doc/") && !path.contains("/source/");
            if used && path.rsplit('/').next() == Some(file) {
                found.push(package);
            }
        } else if let Some(name) = line.trim().strip_suffix(':') {
            package = name;
        }
    }
    // Test versions of LaTeX have the same files.
    found.retain(|p| !p.is_empty() && !p.ends_with("-dev") && p.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c)));
    let same = found.iter().find(|p| p.eq_ignore_ascii_case(title(file)));
    same.or(found.first()).map(|p| (*p).to_owned())
}

/// The lines of the output that explain a failure.
fn reason(output: &str) -> String {
    let lines: Vec<&str> = output.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    lines[lines.len().saturating_sub(6)..].join("\n")
}

/// Whether tlmgr checked the signature of the server's list of packages. That list has the checksums
/// of all packages. Even with `--verify-repo=all`, tlmgr only mentions it if the key is unknown.
fn verified(output: &str, archive: bool) -> bool {
    // Keys of old versions have expired since.
    output.contains("(verified)") || (archive && output.contains("(not verified: valid signature with expired key)"))
}

/// Why the signature could not be checked, if that is what went wrong.
fn unverified(output: &str, archive: bool) -> Option<String> {
    if output.contains("No gpg found") {
        return Some(t!("GnuPG is missing, so the signatures of LaTeX packages cannot be checked. Install it and try again.").to_owned());
    }
    if output.contains("(not verified") && !verified(output, archive) {
        return Some(t!("The signature of the LaTeX package server could not be checked, so it is not used.").to_owned());
    }
    None
}

struct Tlmgr<'a> {
    program: &'a Path,
    texbin: &'a Path,
    /// Options that turned out to be needed.
    options: Vec<String>,
    /// The server whose signature was right.
    trusted: Option<String>,
}

impl<'a> Tlmgr<'a> {
    fn new(program: &'a Path, texbin: &'a Path) -> Self {
        let options = vec!["--verify-repo=all".to_owned(), "--repository".to_owned(), MIRRORS[0].to_owned()];
        Self { program, texbin, options, trusted: None }
    }

    fn once(&self, args: &[&str]) -> Result<(bool, String), String> {
        let all: Vec<&str> = self.options.iter().map(String::as_str).chain(args.iter().copied()).collect();
        run(self.program, &all, Some(self.texbin))
    }

    /// A server that was not tried yet, if the one before did not answer.
    fn other_server(&self, success: bool, output: &str) -> Option<&'static str> {
        let unreachable = !success && output.contains("could not get texlive.tlpdb");
        let fixed = self.options.iter().any(|o| o.starts_with(ARCHIVE));
        MIRRORS.into_iter().find(|m| unreachable && !fixed && !self.options.iter().any(|o| o == m))
    }

    /// Runs tlmgr and repairs what commonly keeps it from working.
    fn run(&mut self, args: &[&str]) -> Result<String, String> {
        let mut updated = false;
        for _ in 0..7 {
            let (success, output) = self.once(args)?;
            let archive = self.options.iter().any(|o| o.starts_with(ARCHIVE));
            if let Some(problem) = unverified(&output, archive) {
                return Err(problem);
            }
            // On Windows, tlmgr.bat also reports success after an error.
            let success = success && verified(&output, archive);
            if let Some(year) = outdated(&output).filter(|_| !archive) {
                self.options.extend(["--repository".to_owned(), format!("{ARCHIVE}/{year}/tlnet-final")]);
            } else if let Some(mirror) = self.other_server(success, &output) {
                // The last one counts.
                self.options.extend(["--repository".to_owned(), mirror.to_owned()]);
            } else if output.contains("tlmgr itself needs to be updated") && !updated {
                updated = true;
                self.once(&["update", "--self"])?;
            } else if output.contains("You don't have permission") && !self.options.iter().any(|o| o == "--usermode") {
                // Installed for all users: put packages into the personal folder instead.
                self.options.insert(0, "--usermode".to_owned());
                self.once(&["init-usertree"])?;
            } else if success {
                self.trusted = self.options.last().cloned();
                return Ok(output);
            } else {
                return Err(reason(&output));
            }
        }
        Err(t!("The package manager of TeX does not work.").to_owned())
    }

    /// Installs a package, but only from a server whose signature is known to be right.
    fn install(&mut self, args: &[&str]) -> Result<String, String> {
        if self.trusted.as_ref() != self.options.last() {
            self.run(&[&["install", "--dry-run"][..], args].concat())?;
        }
        self.run(&[&["install"][..], args].concat())
    }
}

/// The year of this TeX Live, if the server only has packages for a newer one.
fn outdated(output: &str) -> Option<&str> {
    let newer = output.contains("is older than remote repository");
    let year = if newer {
        between(output, "Local TeX Live (", ")")?
    } else {
        output.contains("and the repository are not compatible").then_some(())?;
        output.lines().find_map(|l| l.trim().strip_prefix("local: "))?.trim()
    };
    (year.len() == 4 && year.bytes().all(|b| b.is_ascii_digit())).then_some(year)
}

/// How Fedora, Ubuntu, Arch and macOS Homebrew install programs.
fn system() -> Option<&'static [&'static str]> {
    if cfg!(target_os = "macos") {
        const BREW: [&[&str]; 2] = [&["/opt/homebrew/bin/brew", "install"], &["/usr/local/bin/brew", "install"]];
        return BREW.into_iter().find(|command| Path::new(command[0]).exists());
    }
    const KNOWN: [&[&str]; 3] =
        [&["/usr/bin/dnf", "install", "-y"], &["/usr/bin/apt-get", "install", "-y"], &["/usr/bin/pacman", "-S", "--noconfirm", "--needed"]];
    KNOWN.into_iter().find(|command| cfg!(target_os = "linux") && Path::new(command[0]).exists())
}

/// Whether the app can install programs such as Git.
pub fn has_system() -> bool {
    system().is_some()
}

/// Installs packages of the system. Returns false if there is no such package. The system asks for
/// the password in a window of its own.
fn install_from_system(names: &[&str]) -> Result<bool, String> {
    let root = quiet_command(Path::new("id")).arg("-u").output().is_ok_and(|o| o.stdout.trim_ascii() == b"0");
    let command = system().ok_or(t!("Install the package with the program you installed TeX with."))?;
    let args: Vec<&str> = command.iter().chain(names).copied().collect();
    let (success, output) =
        if root || cfg!(target_os = "macos") { run(Path::new(args[0]), &args[1..], None)? } else { run(Path::new("pkexec"), &args, None)? };
    if success {
        Ok(true)
    } else if ["No match for argument", "Unable to locate package", "target not found"].iter().any(|text| output.contains(text)) {
        Ok(false)
    } else if output.contains("Not authorized") || output.contains("dismissed") {
        Err(t!("Nothing was installed, because the password was not entered.").to_owned())
    } else {
        Err(reason(&output))
    }
}

pub fn install_git() -> Result<(), String> {
    let name = if has_dnf() { "git-core" } else { "git" };
    install_from_system(&[name])?.then_some(()).ok_or_else(|| t!("Your system has no package for it.").to_owned())
}

/// Whether TeX finds the file.
fn finds(texbin: &Path, file: &str) -> bool {
    let kpsewhich = texbin.join(format!("kpsewhich{}", std::env::consts::EXE_SUFFIX));
    run(&kpsewhich, &[file], Some(texbin)).is_ok_and(|(success, output)| success && !output.trim().is_empty())
}

/// Installs the package that has the file. Blocks until it is done; needs the internet.
pub fn install(texbin: &Path, file: &str) -> Result<(), String> {
    if !is_package_file(file) {
        return Err(t!("{file} does not belong to a package.", file));
    }
    let unknown = || t!("No LaTeX package contains {file}. Check that its name is spelled correctly.", file);
    match installer(texbin) {
        Some(Installer::Dnf) => {
            let name = if file == BIBER { "/usr/bin/biber".to_owned() } else { format!("tex({file})") };
            if !install_from_system(&[&name])? {
                return Err(unknown());
            }
        }
        Some(Installer::Mpm(program)) => {
            let name = if file == BIBER { BIBER } else { title(file) };
            let (success, output) = run(&program, &["--install", name], Some(texbin))?;
            if !success {
                return Err(if output.is_empty() { unknown() } else { reason(&output) });
            }
        }
        Some(Installer::Tlmgr(program)) => {
            if !has_curl() {
                return Err(t!("curl is missing, so LaTeX packages cannot be downloaded safely.").to_owned());
            }
            let mut tlmgr = Tlmgr::new(&program, texbin);
            // Most packages have the name of their file, which saves searching for it.
            let name = title(file);
            if name != file && tlmgr.install(&[name]).is_ok() && finds(texbin, file) {
                return Ok(());
            }
            let package = if file == BIBER {
                BIBER.to_owned()
            } else {
                // The name is a search pattern.
                let pattern = format!("/{}", file.replace('+', "."));
                let output = tlmgr.run(&["search", "--global", "--file", &pattern])?;
                package_with(&output, file).ok_or_else(unknown)?
            };
            if file.ends_with(".pfb") {
                // Also enters the font in TeX's list again, in case only that was missing.
                tlmgr.install(&["--reinstall", &package])?;
            } else {
                tlmgr.install(&[&package])?;
            }
        }
        None => return Err(t!("Install the package with the program you installed TeX with.").to_owned()),
    }
    if file != BIBER && !finds(texbin, file) {
        return Err(t!("{file} was installed, but TeX does not find it.", file));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compile::{compile_project, find_texbin};

    #[test]
    fn recognizes_missing_packages() {
        for (log, file) in [
            ("! LaTeX Error: File `moderncv.cls' not found.\n", "moderncv.cls"),
            ("babel.sty:4485: Package babel Error: Unknown option 'ngerman'.\n", "ngerman.ldf"),
            ("biblatex.sty:16481: Package biblatex Error: Style 'apa' not found.\n", "apa.bbx"),
            ("The top-level auxiliary file: h.aux\nI couldn't open style file IEEEtran.bst\n", "IEEEtran.bst"),
            ("./g.tex:4: Font \\x=yfrak10 not loadable: Metric (TFM) file or installed font not found.\n", "yfrak10.tfm"),
            ("Package tikz Error: I did not find the tikz library 'cd'. I looked for files\n", "tikzlibrarycd.code.tex"),
            ("C:/a/chemfig.tex:85: I can't find file `simplekv.tex'.\n", "simplekv.tex"),
            ("! Font file `callig15.pfb' not found.\n", "callig15.pfb"),
            ("\n--- biber ---\nCould not run biber: not found\n", "biber"),
        ] {
            assert_eq!(missing(log).as_deref(), Some(file));
        }
        for log in [
            "LaTeX Error: File `chapter1.tex' not found.",
            "./main.tex:5: I can't find file `chapter1.tex'.",
            "LaTeX Error: File `images/plot.png' not found.",
            "LaTeX Error: File `styles/mine.sty' not found.",
            "LaTeX Error: File `a\" & calc.sty' not found.",
            "LaTeX Error: File `-x.sty' not found.",
            "Output written on main.pdf (1 page).",
        ] {
            assert_eq!(missing(log), None, "{log}");
        }
    }

    #[test]
    fn chooses_the_package_that_has_the_file() {
        let output = "tlmgr.pl: package repository https://example.org (not verified: pubkey missing)\n\
            confproc:\n\ttexmf-dist/doc/latex/confproc/example/IEEEtran.bst\n\
            ieeetran:\n\ttexmf-dist/bibtex/bst/ieeetran/IEEEtran.bst\n";
        assert_eq!(package_with(output, "IEEEtran.bst").as_deref(), Some("ieeetran"));
        let output = "latex-graphics-dev:\n\ttexmf-dist/tex/latex-dev/graphics/color.sty\n\
            other:\n\ttexmf-dist/tex/x/color.sty\ncolor:\n\ttexmf-dist/tex/latex/color/color.sty\n";
        assert_eq!(package_with(output, "color.sty").as_deref(), Some("color"));
        assert_eq!(package_with("", "x.sty"), None);
    }

    #[test]
    fn notices_a_newer_tex_live() {
        assert_eq!(outdated("Local TeX Live (2026) is older than remote repository (2027).\n"), Some("2026"));
        let both = "The TeX Live versions of the local installation\nand the repository are not compatible:\n      local: 2026\n repository: 2027 (x)\n";
        assert_eq!(outdated(both), Some("2026"));
        assert_eq!(outdated("done"), None);
    }

    /// Changes the TeX installation and needs the internet, so it only runs when asked for:
    /// `cargo test -- --ignored installs`
    #[test]
    fn tries_other_servers() {
        assert!(MIRRORS.iter().all(|m| m.starts_with("https://") && !m.contains("mirror.ctan.org")));
        let mut tlmgr = Tlmgr::new(Path::new("tlmgr"), Path::new(""));
        assert_eq!(tlmgr.options, ["--verify-repo=all", "--repository", MIRRORS[0]]);
        let output = "TLPDB::from_file could not get texlive.tlpdb from: https://example.org";
        assert_eq!(tlmgr.other_server(true, output), None);
        assert_eq!(tlmgr.other_server(false, "No space left"), None);
        for mirror in &MIRRORS[1..] {
            assert_eq!(tlmgr.other_server(false, output), Some(*mirror));
            tlmgr.options.extend(["--repository".to_owned(), (*mirror).to_owned()]);
        }
        assert_eq!(tlmgr.other_server(false, output), None);
        assert!(reason("not verified: pubkey missing").contains("pubkey missing"));
    }

    #[test]
    fn only_trusts_servers_with_the_right_signature() {
        let server = |state: &str| format!("tlmgr.pl: package repository https://example.org ({state})\nxurl:\n");
        assert!(verified(&server("verified"), false));
        assert_eq!(unverified(&server("verified"), false), None);
        for state in ["pubkey missing", "gpg unavailable", "valid signature with expired key"] {
            let output = server(&format!("not verified: {state}"));
            assert!(!verified(&output, false), "{state}");
            assert!(unverified(&output, false).is_some(), "{state}");
        }
        assert!(verified(&server("not verified: valid signature with expired key"), true));
        assert!(!verified(&server("not verified: pubkey missing"), true));
        let output = "tlmgr.pl: No gpg found, verification explicitly requested on command line, quitting.";
        assert!(!verified(output, false));
        assert!(unverified(output, false).unwrap().contains("GnuPG"));
    }

    #[test]
    #[ignore]
    fn installs_what_a_document_needs() {
        let texbin = find_texbin().expect("TeX should be installed");
        let dir = std::env::temp_dir().join(format!("rustytex-packages-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let main = dir.join("main.tex");
        let text = "\\documentclass{article}\n\\usepackage{xurl}\n\\usepackage{algorithm2e}\n\\usepackage{chemfig}\n\\usepackage[T1]{fontenc}\n\\usepackage{calligra}\n\\begin{document}\n{\\calligra Bonjour}\n\
            \\begin{algorithm}[H]\\KwData{x}\\end{algorithm}\n\\chemfig{A-B}\n\\end{document}\n";
        fs::write(&main, text).unwrap();
        let mut installed = Vec::new();
        let result = loop {
            let result = compile_project(&dir, &main, &texbin);
            let Some(file) = missing(&result.log) else {
                break result;
            };
            assert!(!installed.contains(&file), "{file} is still missing after installing it");
            println!("installing {file}");
            install(&texbin, &file).unwrap_or_else(|e| panic!("{file}: {e}"));
            installed.push(file);
        };
        assert!(result.ok, "{}", result.log);
        assert!(!installed.is_empty(), "the packages were there already, so nothing was tested");
        let error = install(&texbin, "no-such-package-exists.sty").unwrap_err();
        assert!(error.contains("spelled correctly"), "{error}");
        let _ = fs::remove_dir_all(&dir);
    }
}
