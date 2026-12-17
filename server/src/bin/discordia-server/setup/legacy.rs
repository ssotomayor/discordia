//! A machine set up as Discordia: systemd units, a system user, `/var/lib`
//! data, or a compose project with named volumes. Setup offers to move them to
//! the Gromi names, copying the data and leaving the old copy; never silently.

use std::path::{Path, PathBuf};

use super::{Step, run_step};

const LEGACY_UNITS: [&str; 2] = ["discordia-server", "discordia-rendezvous"];
const LEGACY_USER: &str = "discordia";
const LEGACY_DATA: &str = "var/lib/discordia";
const LEGACY_CONFIG: &str = "etc/discordia/discordia.toml";
const LEGACY_DOCKER_DIR: &str = "opt/discordia";
const LEGACY_DOCKER_CONFIG: &str = "discordia.toml";
/// Compose project `discordia`, as `setup --docker` named it, and the new names.
const LEGACY_VOLUMES: [(&str, &str); 2] = [
    ("discordia_discordia-data", "gromi_gromi-data"),
    ("discordia_rendezvous-data", "gromi_rendezvous-data"),
];
/// Has `sh` and `cp`, and is already what our images are built on.
const COPY_IMAGE: &str = "debian:bookworm-slim";

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Found {
    pub units: Vec<&'static str>,
    pub data: bool,
    pub config: bool,
    pub docker_dir: bool,
    pub volumes: Vec<(&'static str, &'static str)>,
}

impl Found {
    pub fn is_empty(&self) -> bool {
        *self == Found::default()
    }

    pub fn describe(&self, root: &Path) -> Vec<String> {
        let mut lines = Vec::new();
        for unit in &self.units {
            lines.push(format!("systemd unit {unit}.service"));
        }
        if self.data {
            lines.push(format!("data in {}", root.join(LEGACY_DATA).display()));
        }
        if self.config {
            lines.push(format!("config {}", root.join(LEGACY_CONFIG).display()));
        }
        if self.docker_dir {
            lines.push(format!(
                "compose project in {}",
                root.join(LEGACY_DOCKER_DIR).display()
            ));
        }
        for (old, _) in &self.volumes {
            lines.push(format!("Docker volume {old}"));
        }
        lines
    }
}

/// `root` is `/` outside tests; `volume_exists` asks Docker.
pub fn detect(root: &Path, volume_exists: impl Fn(&str) -> bool) -> Found {
    let units = LEGACY_UNITS
        .into_iter()
        .filter(|unit| {
            root.join(format!("etc/systemd/system/{unit}.service"))
                .exists()
        })
        .collect();
    let docker_dir = root
        .join(LEGACY_DOCKER_DIR)
        .join("docker-compose.yml")
        .exists();
    Found {
        units,
        data: root.join(LEGACY_DATA).is_dir(),
        config: root.join(LEGACY_CONFIG).is_file(),
        docker_dir,
        volumes: LEGACY_VOLUMES
            .into_iter()
            .filter(|(old, _)| volume_exists(old))
            .collect(),
    }
}

pub fn docker_volume_exists(name: &str) -> bool {
    std::process::Command::new("docker")
        .args(["volume", "inspect", name])
        .output()
        .is_ok_and(|o| o.status.success())
}

/// Every step skips itself once done, so a rerun after a failure resumes.
pub fn plan(found: &Found, root: &Path, new_config: &Path, new_docker_dir: &Path) -> Vec<Step> {
    let mut steps = Vec::new();
    let path = |p: &str| root.join(p).to_string_lossy().into_owned();
    if !found.units.is_empty() {
        let mut argv = vec!["systemctl", "disable", "--now"];
        argv.extend(found.units.iter().copied());
        steps.push(run_step(&argv));
    }
    let (old_data, new_data) = (path(LEGACY_DATA), path("var/lib/gromi"));
    if found.data {
        steps.push(Step::Run {
            argv: ["cp", "-a", &old_data, &new_data]
                .map(String::from)
                .to_vec(),
            unless: Some(["test", "-e", &new_data].map(String::from).to_vec()),
        });
        steps.push(run_step(&["diff", "-r", &old_data, &new_data]));
        steps.push(moved_note(&root.join(LEGACY_DATA), &new_data));
        steps.push(Step::Run {
            argv: ["usermod", "-l", "gromi", "-d", &new_data, LEGACY_USER]
                .map(String::from)
                .to_vec(),
            unless: Some(["id", "-u", "gromi"].map(String::from).to_vec()),
        });
        steps.push(Step::Run {
            argv: ["groupmod", "-n", "gromi", LEGACY_USER]
                .map(String::from)
                .to_vec(),
            unless: Some(["getent", "group", "gromi"].map(String::from).to_vec()),
        });
    }
    if found.config && !new_config.exists() {
        let old = std::fs::read_to_string(root.join(LEGACY_CONFIG)).unwrap_or_default();
        steps.push(Step::Write {
            path: new_config.to_path_buf(),
            contents: old.replace(&old_data, &new_data),
            mode: 0o640,
        });
    }
    let old_dir = root.join(LEGACY_DOCKER_DIR);
    if found.docker_dir {
        let compose = old_dir
            .join("docker-compose.yml")
            .to_string_lossy()
            .into_owned();
        steps.push(run_step(&["docker", "compose", "-f", &compose, "down"]));
        for (file, to) in [
            (LEGACY_DOCKER_CONFIG, "gromi.toml"),
            (".env", ".env"),
            ("livekit.yaml", "livekit.yaml"),
        ] {
            let target = new_docker_dir.join(to);
            if let Ok(contents) = std::fs::read_to_string(old_dir.join(file))
                && !target.exists()
            {
                steps.push(Step::Write {
                    path: target,
                    contents,
                    mode: if file == "livekit.yaml" { 0o644 } else { 0o600 },
                });
            }
        }
    }
    for (old, new) in &found.volumes {
        steps.push(Step::Run {
            argv: ["docker", "volume", "create", new]
                .map(String::from)
                .to_vec(),
            unless: Some(
                ["docker", "volume", "inspect", new]
                    .map(String::from)
                    .to_vec(),
            ),
        });
        let (from, to) = (format!("{old}:/from:ro"), format!("{new}:/to"));
        steps.push(run_step(&[
            "docker",
            "run",
            "--rm",
            "-v",
            &from,
            "-v",
            &to,
            COPY_IMAGE,
            "sh",
            "-c",
            "cp -a /from/. /to/ && diff -r /from /to",
        ]));
    }
    if found.docker_dir {
        steps.push(moved_note(&old_dir, &new_docker_dir.to_string_lossy()));
    }
    steps
}

fn moved_note(old: &Path, new: &str) -> Step {
    Step::Write {
        path: old.join(discordia_server::protocol::legacy::MOVED_NOTE),
        contents: format!(
            "gromi-server setup copied this to {new}.\n\
             Gromi no longer reads it. It is kept as a backup and safe to delete once Gromi works.\n"
        ),
        mode: 0o644,
    }
}

pub fn root() -> PathBuf {
    PathBuf::from("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn argvs(steps: &[Step]) -> Vec<String> {
        steps
            .iter()
            .filter_map(|s| match s {
                Step::Run { argv, .. } => Some(argv.join(" ")),
                Step::Write { path, .. } => Some(format!("write {}", path.display())),
                Step::Note(_) => None,
            })
            .collect()
    }

    #[test]
    fn a_clean_machine_finds_nothing() {
        let root = tempfile::tempdir().unwrap();
        assert!(detect(root.path(), |_| false).is_empty());
    }

    #[test]
    fn a_systemd_install_is_copied_verified_and_its_config_repointed() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        std::fs::create_dir_all(r.join("etc/systemd/system")).unwrap();
        std::fs::write(r.join("etc/systemd/system/discordia-server.service"), "").unwrap();
        std::fs::create_dir_all(r.join("var/lib/discordia/server")).unwrap();
        std::fs::create_dir_all(r.join("etc/discordia")).unwrap();
        let old_data = r.join("var/lib/discordia");
        std::fs::write(
            r.join(LEGACY_CONFIG),
            format!("[server]\ndata_dir = \"{}/server\"\n", old_data.display()),
        )
        .unwrap();
        let found = detect(r, |_| false);
        assert_eq!(found.units, vec!["discordia-server"]);
        assert!(found.data && found.config && !found.docker_dir);
        let new_config = r.join("etc/gromi/gromi.toml");
        let steps = plan(&found, r, &new_config, &r.join("opt/gromi"));
        let runs = argvs(&steps);
        assert!(runs[0].starts_with("systemctl disable --now discordia-server"));
        assert!(runs.iter().any(|s| s.starts_with("cp -a ")));
        assert!(runs.iter().any(|s| s.starts_with("diff -r ")));
        assert!(runs.iter().any(|s| s.contains("MOVED-TO-GROMI.txt")));
        assert!(
            !runs.iter().any(|s| s.starts_with("rm ")),
            "nothing is deleted"
        );
        let config = steps.iter().find_map(|s| match s {
            Step::Write { path, contents, .. } if *path == new_config => Some(contents.clone()),
            _ => None,
        });
        assert_eq!(
            config.unwrap(),
            format!(
                "[server]\ndata_dir = \"{}/server\"\n",
                r.join("var/lib/gromi").display()
            )
        );
    }

    #[test]
    fn a_compose_install_copies_its_volumes_and_files() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        let old = r.join(LEGACY_DOCKER_DIR);
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("docker-compose.yml"), "name: discordia\n").unwrap();
        std::fs::write(old.join(LEGACY_DOCKER_CONFIG), "[server]\n").unwrap();
        std::fs::write(old.join(".env"), "LIVEKIT_API_KEY=k\n").unwrap();
        let found = detect(r, |v| v == "discordia_discordia-data");
        assert!(found.docker_dir);
        assert_eq!(
            found.volumes,
            vec![("discordia_discordia-data", "gromi_gromi-data")]
        );
        let new_dir = r.join("opt/gromi");
        let runs = argvs(&plan(&found, r, &new_dir.join("gromi.toml"), &new_dir));
        assert!(runs.iter().any(|s| s.ends_with("docker-compose.yml down")));
        assert!(
            runs.iter()
                .any(|s| s == &format!("write {}", new_dir.join("gromi.toml").display()))
        );
        assert!(
            runs.iter()
                .any(|s| s == &format!("write {}", new_dir.join(".env").display()))
        );
        assert!(
            runs.iter()
                .any(|s| s.contains("discordia_discordia-data:/from:ro"))
        );
        assert!(
            !runs
                .iter()
                .any(|s| s.contains("volume rm") || s.contains("down -v"))
        );
    }

    #[test]
    fn a_second_run_writes_no_config_over_gromis() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        std::fs::create_dir_all(r.join("etc/discordia")).unwrap();
        std::fs::write(r.join(LEGACY_CONFIG), "[server]\n").unwrap();
        let new_config = r.join("etc/gromi/gromi.toml");
        std::fs::create_dir_all(new_config.parent().unwrap()).unwrap();
        std::fs::write(&new_config, "[server]\nquic_port = 1\n").unwrap();
        let steps = plan(&detect(r, |_| false), r, &new_config, &r.join("opt/gromi"));
        assert!(argvs(&steps).is_empty());
    }
}
