//! Steps in containers, where the kernel shuts each of them in with an image and a network of its own.

use crate::door::{self, Terminal};
use crate::hands::Hands;
use crate::image::{Image, Images};
use crate::job::{Cached, On, Step};
use crate::limits::Limits;
use crate::log::{self, Written};
use crate::programs::{OURS, Running, WORK, confined, run};
use crate::proxy::{HERE, Proxy, Reach, SOCKET, is_here};
use crate::sandbox::{At, Pod, Program, way_out};
use crate::{Result, Trouble, While, folder};
use serde_json::Value;
use std::collections::{BTreeMap, VecDeque};
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::ExitStatus;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use workflows::definition::{Kind, Service};
use workflows::doors::DoorKind;
use workflows::origin::UsedImage;

/// Code that is in a folder of this machine, and not on a server.
#[derive(Clone, Debug)]
pub struct OnDisk {
    pub folder: PathBuf,
    pub commit: Option<String>,
}

/// What all containers of this machine have in common.
pub struct Containers {
    /// What steps work on, if not what their run is about.
    pub code: Option<OnDisk>,
    /// This program, to be started again inside a step's network.
    pub program: PathBuf,
    pub images: Images,
    pub limits: Limits,
    /// For steps that name no image.
    pub image: String,
    /// Has the browser that agents use.
    pub browser: String,
    /// Everything but the hosts, which come from the workflow.
    pub reach: Reach,
}
impl Containers {
    /// The server's address as steps reach it.
    pub fn url_inside(&self, url: &str) -> String {
        let (host, port) = &self.reach.server;
        if is_here(host) { format!("http://{HERE}:{port}") } else { url.to_owned() }
    }
}

/// How long the command of a preview may take before it answers.
const READY: Duration = Duration::from_secs(30 * 60);

/// A step's environment, and folders of this machine with where the step finds them.
pub type Given = (Vec<(String, String)>, Vec<(PathBuf, String)>);

impl Step<'_> {
    pub fn in_containers(&self, c: &Containers, room: &Path, secrets: &BTreeMap<String, String>) -> Result<Value> {
        let (here, w) = (self.here, self.w);
        let root = here.users.root();
        fs::create_dir(room.join("net")).while_("Making a folder for the step")?;

        // Fetched first, because they take longest and nothing else depends on them.
        let name = w.image.as_deref().unwrap_or(&c.image);
        let image = c.images.get(name, self.go_on)?;
        self.note(&format!("Image {name}, {}", image.digest));
        let images: Vec<Image> =
            w.services.iter().map(|v| c.images.get(&v.image, self.go_on)).collect::<Result<_>>()?;

        let names = std::iter::once(name).chain(w.services.iter().map(|v| v.image.as_str()));
        let used = names.zip(std::iter::once(&image).chain(&images));
        let used = used.map(|(n, i)| UsedImage { name: n.to_owned(), digest: i.digest.clone() });
        self.images.lock().unwrap_or_else(PoisonError::into_inner).extend(used);

        let workbench = w.door.as_ref().filter(|d| d.kind == DoorKind::Workbench);
        let mut keeping = workbench.map(|d| self.check_out_branch(room, d)).transpose()?;
        match &c.code {
            _ if keeping.is_some() => {}
            Some(code) => self.copy(room, code)?,
            None => self.check_out(room)?,
        }
        if !self.fill(room)? {
            return Ok(Value::Null);
        }
        let on = On { digest: &image.digest, files: Some(&image.files) };
        let caches: Vec<Cached> =
            w.cache.iter().enumerate().map(|(n, c)| self.restore(room, n, c, on)).collect::<Result<_>>()?;

        let group = c.limits.group(&room.file_name().unwrap_or_default().to_string_lossy()[..16], w.size);
        let group = group.while_("Setting the step's limits")?;
        let mut reach = c.reach.clone();
        reach.hosts = w.reach.clone();
        let log = self.log.clone();
        let tell = self.tell.clone();
        let net = room.join("net");
        // Open until the step has ended.
        let _way_out = Proxy::serve(
            &net,
            reach,
            move |host| {
                let text = format!("Blocked a connection to {host}. Add it to may.reach in the workflow to allow it");
                let _ = log.send(Written::Note(text));
            },
            move |host| {
                let (answer, agreed) = std::sync::mpsc::channel();
                tell.send((host.to_owned(), answer)).is_ok() && agreed.recv().unwrap_or(false)
            },
            self.asks.clone(),
        )
        .while_("Opening the way out")?;
        folder::own(&net.join(SOCKET), root).while_("Opening the way out")?;
        let mut pod = Pod::open(&c.program, here.users, room, group)?;

        let mut services: Vec<Running> = Vec::new();
        for (n, (v, image)) in w.services.iter().zip(&images).enumerate() {
            services.push(self.serve(c, &pod, n, v, image)?);
        }
        let (env, folders) = self.prepare(c, room, &image, &caches, secrets)?;
        let given = (env, folders);
        let ended = match (w.kind, &mut keeping) {
            (_, Some(k)) if w.door.as_ref().is_some_and(|d| d.agent) => {
                self.agents_workbench(c, &pod, room, &image, given, k).map(Some)
            }
            (_, Some(k)) => self.workbench(c, &pod, room, &image, given, k).map(Some),
            (Kind::Command, None) => {
                let command = w.command.as_deref().unwrap_or_default();
                self.command(c, &pod, room, command, &image, given).map(Some)
            }
            (Kind::Agent, None) => {
                let hands = Hands {
                    step: self,
                    c,
                    pod: &pod,
                    room,
                    visit: Default::default(),
                    browser: Default::default(),
                    stood: Default::default(),
                };
                hands.work(&image, given.0, given.1).map(|()| None)
            }
            _ => Err(Trouble::Failed("This machine cannot do this kind of step. Update its runner program.".into())),
        }?;
        drop(services);
        let ran_out = pod.group.ran_out();
        let lost = !pod.alive();
        drop(pod);

        let Some(status) = ended else {
            self.keep(room)?;
            self.save_all(room, &caches)?;
            return Ok(Value::Null);
        };
        let ended = if status.success() {
            Ok(())
        } else if ran_out {
            let (_, memory) = w.size.holds();
            Err(Trouble::Failed(format!("It used up the {memory} GB of memory of its machine size.")))
        } else if lost {
            Err(Trouble::Failed("The step's network was lost on this machine. Run it again.".into()))
        } else {
            Self::ended(status)
        };
        self.close(room, &caches, ended)
    }
    /// Starts another program that the step uses, and waits until it answers.
    fn serve(&self, c: &Containers, pod: &Pod, n: usize, v: &Service, image: &Image) -> Result<Running> {
        let doing = format!("Starting the service {}", v.image);
        let (said, output) = std::io::pipe().while_(&doing)?;
        let output = std::os::fd::OwnedFd::from(output).into();
        let mut env = image.env.clone();
        env.extend(v.env.clone());
        let command = match &v.run {
            Some(run) => vec!["sh".into(), "-ec".into(), run.clone()],
            None => image.command.clone(),
        };
        if command.is_empty() {
            return Err(Trouble::Failed(format!("{doing}: the image runs nothing by itself. Give it a run.")));
        }
        let p = Program { command, at: image.at.clone(), env, folders: Vec::new(), output: At::File(&output) };
        let mut service = pod.start(&format!("service-{n}"), image, &p)?;
        drop(output);
        // The last it said explains why it does not start.
        let last = Arc::new(Mutex::new(VecDeque::new()));
        let kept = last.clone();
        let reading = std::thread::spawn(move || {
            for line in BufReader::new(said).split(b'\n').map_while(std::result::Result::ok) {
                if let Ok(mut l) = kept.lock() {
                    l.push_back(String::from_utf8_lossy(&line[..line.len().min(2000)]).into_owned());
                    if l.len() > 20 {
                        l.pop_front();
                    }
                }
            }
        });
        let seconds = v.seconds.unwrap_or(60);
        let until = Instant::now() + Duration::from_secs(seconds);
        let mut answers = pod.answers(&c.program, v.port)?;
        let why = loop {
            if answers.ended() {
                self.note(&format!("Service {} answers at port {}", v.image, v.port));
                return Ok(service);
            } else if service.ended() {
                break "it ended by itself".to_owned();
            } else if Instant::now() > until {
                break format!("nothing answered at port {} after {seconds} seconds", v.port);
            } else if !(self.go_on)() {
                return Err(Trouble::Stopped);
            }
            std::thread::sleep(Duration::from_millis(50));
        };
        drop(service);
        // What it said may still be on its way. Something it started could hold on for longer.
        let until = Instant::now() + Duration::from_secs(2);
        while !reading.is_finished() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));
        }
        let last = last.lock().map(|l| Vec::from(l.clone()).join("\n")).unwrap_or_default();
        let _ = self.log.send(Written::Bytes(format!("{last}\n").into_bytes()));
        Err(Trouble::Failed(format!("{doing} failed: {why}.")))
    }

    /// The environment of the step's own programs, and the folders they find.
    fn prepare(
        &self,
        c: &Containers,
        room: &Path,
        image: &Image,
        caches: &[Cached],
        secrets: &BTreeMap<String, String>,
    ) -> Result<Given> {
        let doing = "Preparing the step";
        let (here, w) = (self.here, self.w);
        let ours = room.join("ours");
        if let Some(s) = &w.setup {
            fs::write(ours.join("setup"), s).while_(doing)?;
        }
        self.hand_over(&ours)?;
        if let Some(ca) = &here.ca {
            fs::copy(ca, ours.join("ca.pem")).while_(doing)?;
        }
        let url = here.url_inside();
        let mut env: Vec<(String, String)> = vec![
            ("PATH".into(), "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin".into()),
            ("HOME".into(), "/root".into()),
        ];
        env.extend(image.env.clone());
        env.extend(way_out(&url, here.ca.is_some()));
        env.extend(self.settings(&url, OURS));
        env.extend(c.code.iter().filter_map(|c| Some(("COMMIT".into(), c.commit.clone()?))));
        env.extend(w.env.clone());
        env.extend(secrets.clone());

        let proofs = room.join("proofs");
        if !w.prove.is_empty() {
            for d in [&proofs, &ours.join("proofs")] {
                fs::create_dir(d).while_(doing)?;
                folder::allow(d, 0o755).while_(doing)?;
            }
            env.extend(self.proofs.put(&proofs, &format!("{OURS}/proofs"))?);
        }
        let mut folders = vec![(room.join("work"), WORK.to_owned()), (ours, OURS.to_owned())];
        if !w.prove.is_empty() {
            folders.push((proofs, format!("{OURS}/proofs")));
        }
        for (n, c) in caches.iter().enumerate() {
            for (i, path) in c.of.paths.iter().enumerate().filter(|(_, p)| p.starts_with('/')) {
                folders.push((room.join(format!("caches/{n}/{i}")), path.clone()));
            }
        }
        Ok((env, folders))
    }
    /// Runs what the step is about.
    fn command(
        &self,
        c: &Containers,
        pod: &Pod,
        room: &Path,
        command: &str,
        image: &Image,
        (mut env, folders): Given,
    ) -> Result<ExitStatus> {
        let doing = "Preparing the command";
        let (here, w) = (self.here, self.w);
        fs::write(room.join("ours/script"), command).while_(doing)?;
        // Stops at the first command that fails, also in the middle of a pipe where the shell can.
        let with_shell = |file: &str| {
            format!(
                "if command -v bash >/dev/null 2>&1; then exec bash -eo pipefail {OURS}/{file}; fi; exec sh -e {OURS}/{file}"
            )
        };
        let setup = w.setup.as_ref().map_or(String::new(), |_| {
            let run = with_shell("setup");
            format!(
                "({run}) || {{ code=$?; echo \"[Setting up the environment ended with code $code.]\"; exit $code; }}; "
            )
        });
        let start = with_shell("script");
        if let Some(d) = w.door.as_ref().filter(|d| d.kind == DoorKind::Terminal) {
            env.push(("TERM".into(), "xterm-256color".into()));
            let first = if d.command_first {
                format!("({setup}{start}); code=$?; echo; echo \"The step's command ended with code $code.\"; ")
            } else if w.setup.is_some() {
                // They look into it too if it is what fails.
                format!("({}); ", with_shell("setup"))
            } else {
                String::new()
            };
            let shell = format!(
                "{first}echo \"The step's command is in {OURS}/script. Its secrets are not set here.\"; \
                 if command -v bash >/dev/null 2>&1; then exec bash; fi; exec sh"
            );
            let command = vec!["sh".into(), "-c".into(), shell];
            let (terminal, theirs) = Terminal::new(self.signs.clone())?;
            folder::own_open(&theirs, here.users.root()).while_(doing)?;
            let p = Program { command, at: WORK.into(), env, folders, output: At::Terminal(&theirs, &c.program) };
            let mut running = pod.start("command", image, &p)?;
            drop(theirs);
            let reader = std::thread::spawn(terminal.show(Some(&self.log))?);
            let open = terminal.open(self.s, &w.attempt, None, self.go_on)?;
            let status = running.wait(self.go_on);
            drop(running);
            let _ = reader.join();
            drop(open);
            // How the last thing they typed ended says nothing about the terminal.
            return status.map(|_| ExitStatus::default());
        }
        let (said, output) = std::io::pipe().while_(doing)?;
        let output = std::os::fd::OwnedFd::from(output).into();
        let command = vec!["sh".into(), "-c".into(), setup + &start];
        let p = Program { command, at: WORK.into(), env, folders, output: At::File(&output) };
        let mut running = pod.start("command", image, &p)?;
        drop(output);
        let log = self.log.clone();
        let reader = std::thread::spawn(move || log::read(said, &log));
        let status = match &w.door {
            Some(d) => self.preview(c, pod, room, d.port, &mut running),
            None => running.wait(self.go_on),
        };
        // Whatever it left running is ended with it.
        drop(running);
        let _ = reader.join();
        status
    }

    /// Lets visitors in once the command answers at its port, and until it ends.
    fn preview(&self, c: &Containers, pod: &Pod, room: &Path, port: u16, running: &mut Running) -> Result<ExitStatus> {
        let until = Instant::now() + READY;
        let mut answers = pod.answers(&c.program, port)?;
        while !answers.ended() {
            if running.ended() {
                return running.wait(self.go_on);
            } else if Instant::now() > until {
                let minutes = READY.as_secs() / 60;
                return Err(Trouble::Failed(format!("Nothing answered at port {port} after {minutes} minutes.")));
            } else if !(self.go_on)() {
                return Err(Trouble::Stopped);
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        self.note(&format!("It answers at port {port}. The preview is open"));
        let net = room.join("net");
        let _open = door::port(self.s, &self.w.attempt, pod, &c.program, &net, port, self.go_on)?;
        running.wait(self.go_on)
    }

    /// Copies what Git knows or would add, as it is now, with the last commit to compare to.
    fn copy(&self, room: &Path, c: &OnDisk) -> Result<()> {
        let doing = format!("Copying {}", c.folder.display());
        let ours = |program: &str, at: &Path| {
            let mut p = std::process::Command::new(program);
            p.current_dir(at).stdin(std::process::Stdio::null());
            p
        };
        let list = ours("git", &c.folder)
            .args(["ls-files", "--cached", "--others", "--exclude-standard", "-z"])
            .output()
            .while_(&doing)?;
        if !list.status.success() {
            return Err(Trouble::Failed(format!("{doing}: {}", String::from_utf8_lossy(&list.stderr).trim())));
        }
        // Git still lists what was deleted since the last commit.
        let there = |name: &&[u8]| {
            let name = Path::new::<std::ffi::OsStr>(std::os::unix::ffi::OsStrExt::from_bytes(name));
            !name.as_os_str().is_empty() && c.folder.join(name).symlink_metadata().is_ok()
        };
        let mut names: Vec<&[u8]> = list.stdout.split(|b| *b == 0).filter(there).filter(|n| self.is_given(n)).collect();
        names.sort_unstable();
        names.dedup();
        let count = names.len();
        let near = room.join("near");
        fs::create_dir(&near).while_(&doing)?;
        let (names_at, packed) = (near.join("names"), room.join("code.tar"));
        fs::write(&names_at, names.join(&0)).while_(&doing)?;
        let mut tar = ours("tar", &c.folder);
        tar.args(["--create", "--no-recursion", "--null", "--verbatim-files-from", "--files-from"]).arg(&names_at);
        run(tar.arg("--file").arg(&packed), &doing, self.go_on)?;
        if c.commit.is_some() && self.w.only.is_empty() {
            let copy = near.join("git");
            let from = format!("file://{}", c.folder.display());
            let mut git = ours("git", &near);
            git.args(["clone", "--quiet", "--depth", "1", "--no-checkout", "--", &from]).arg(&copy);
            run(&mut git, &doing, self.go_on)?;
            let mut git = ours("git", &copy);
            run(git.args(["reset", "--quiet"]), &doing, self.go_on)?;
            let mut git = ours("git", &copy);
            run(git.args(["remote", "remove", "origin"]), &doing, self.go_on)?;
            let mut tar = ours("tar", &copy);
            run(tar.arg("--append").arg("--file").arg(&packed).arg(".git"), &doing, self.go_on)?;
        }
        folder::own(&packed, self.here.users.root()).while_(&doing)?;
        let work = room.join("work");
        let mut tar = confined(self.here.users, &work, "tar");
        tar.args(["--extract", "--no-same-owner", "--file"]).arg(&packed).arg("--directory").arg(&work);
        run(&mut tar, &doing, self.go_on)?;
        fs::remove_file(&packed).while_(&doing)?;
        fs::remove_dir_all(&near).while_(&doing)?;
        self.note(&format!("Copied {count} files from {}", c.folder.display()));
        Ok(())
    }
}
