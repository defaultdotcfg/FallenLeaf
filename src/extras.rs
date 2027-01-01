//! what's laid over the title: the port's own files, that are always on and aren't told of, and the mods in folders of the card.
//! A mod is a folder in "mods" w/ "romfs" in it, laid out like the title's files, and maybe a mod.txt that tells its name.
//! What's switched off is kept by its key, a line each, so that whatever is new begins on
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// a folder named like that is how other systems have one mod alone, still taken, over all the others
pub const TITLE: &str = "0004000000086300";
const OFF: &str = "desligados.txt";
/// the port's other cameras, switched like a mod though there's no folder of it
pub const CAMERAS: &str = "fallenleaf-cameras";

/// which of ours has each of our files
const FILES: [(&str, &str); 5] = [
    ("Layout/msgWin/msg_win.arc", "fallenleaf-balao"),
    ("Layout/selWin/slct_win.arc", "fallenleaf-escolhas"),
    ("Layout/selWin/cmn_slct_win.arc", "fallenleaf-escolhas"),
    ("Layout/Menu/time_bel_win.arc", "fallenleaf-bells"),
    ("Layout/Title/opng_titl.arc", "fallenleaf-logo"),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Extra {
    pub key: String,
    pub name: String,
    pub tells: String,
    /// who made it, empty when it doesn't say
    pub who: String,
    pub on: bool,
}

#[derive(Debug, Clone)]
pub struct Extras {
    place: PathBuf,
    off: BTreeSet<String>,
}

fn ours(key: &str) -> bool {
    FILES.iter().any(|(_, own)| *own == key)
}

/// a line of a mod.txt, short enough for the screen
fn line(text: &str, names: &[&str]) -> Option<String> {
    let of = text.lines().filter_map(|line| line.split_once('=')).find(|(name, _)| names.contains(&name.trim_start_matches('\u{FEFF}').trim().to_lowercase().as_str()))?.1.trim();
    (!of.is_empty()).then(|| of.chars().filter(|c| !c.is_control()).take(90).collect())
}

fn filled(folder: &Path) -> bool {
    ["romfs", "romfs_ext"].iter().any(|part| std::fs::read_dir(folder.join(part)).is_ok_and(|mut all| all.next().is_some()))
}

impl Extras {
    /// `root` is the port's folder
    pub fn new(root: &Path) -> Extras {
        let place = root.join("mods");
        let off = std::fs::read_to_string(place.join(OFF)).unwrap_or_default().lines().map(|line| line.trim().to_owned()).filter(|line| !line.is_empty()).collect();
        Extras { place, off }
    }

    pub fn on(&self, key: &str) -> bool {
        // (ours had switches once, some may still be written down as off)
        ours(key) || !self.off.contains(key)
    }

    /// the folders that aren't ours, by name
    fn others(&self) -> Vec<String> {
        let mut all: Vec<String> = std::fs::read_dir(&self.place).into_iter().flatten().flatten()
            .filter_map(|entry| entry.file_name().into_string().ok())
            .filter(|name| !ours(name) && filled(&self.place.join(name)))
            .collect();
        all.sort_by_key(|name| (name == TITLE, name.to_lowercase()));
        all
    }

    /// all there is to switch
    pub fn list(&self) -> Vec<Extra> {
        self.others().into_iter().map(|key| {
            let text = std::fs::read(self.place.join(&key).join("mod.txt")).map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).unwrap_or_default();
            Extra {
                name: line(&text, &["nome", "name", "nombre"]).unwrap_or_else(|| if key == TITLE { "Arquivos soltos na pasta do jogo".to_owned() } else { key.clone() }),
                tells: line(&text, &["descricao", "descrição", "description", "descripcion", "descripción"]).unwrap_or_else(|| format!("mods/{key}")),
                who: line(&text, &["autor", "author"]).unwrap_or_default(),
                on: self.on(&key),
                key,
            }
        }).collect()
    }

    pub fn turn(&mut self, key: &str) -> Result<(), String> {
        let mut off = self.off.clone();
        if !off.remove(key) {
            off.insert(key.to_owned());
        }
        let text: String = off.iter().flat_map(|key| [key.as_str(), "\n"]).collect();
        let to = self.place.join(OFF);
        std::fs::create_dir_all(&self.place).and_then(|()| std::fs::write(&to, text)).map_err(|error| error.to_string())?;
        self.off = off;
        Ok(())
    }

    /// what's to be laid over the title, the last over the others
    pub fn folders(&self) -> Vec<PathBuf> {
        let mut ours: Vec<&str> = FILES.iter().map(|(_, key)| *key).collect();
        ours.dedup();
        ours.into_iter().map(str::to_owned).chain(self.others()).filter(|key| self.on(key)).map(|key| self.place.join(key)).filter(|folder| filled(folder)).collect()
    }

    /// what was laid b4 there were switches: ours, all of them, and the title's own folder
    pub fn before(&self) -> Vec<PathBuf> {
        let all = Extras { place: self.place.clone(), off: BTreeSet::new() };
        all.folders().into_iter().filter(|folder| folder.ends_with(TITLE) || FILES.iter().any(|(_, key)| folder.ends_with(key))).collect()
    }

    /// our files each go to the folder of what they do. `ours` has them as this version makes them, none when they were put on
    /// the card by hand. In the title's own folder, where they were b4, only those that are ours are taken out
    pub fn settle(&self, ours: &[(String, &[u8])]) -> std::io::Result<Vec<String>> {
        let mut said = Vec::new();
        for (name, key) in FILES {
            let (was, to) = (self.place.join(TITLE).join("romfs").join(name), self.place.join(key).join("romfs").join(name));
            let own = ours.iter().find(|(own, _)| own == name).map(|(_, file)| *file);
            let old = std::fs::read(&was).ok();
            let is_ours = old.as_ref().is_some_and(|old| own.is_none_or(|own| old == own || older(old, own)));
            match own {
                Some(own) if std::fs::read(&to).ok().as_deref() != Some(own) => {
                    std::fs::create_dir_all(to.parent().unwrap())?;
                    let new = to.with_extension("novo");
                    std::fs::write(&new, own)?;
                    let _ = std::fs::remove_file(&to);
                    std::fs::rename(&new, &to)?;
                    said.push(format!("mod gravado: {key}/{name}"));
                }
                None if is_ours && !to.exists() => {
                    std::fs::create_dir_all(to.parent().unwrap())?;
                    std::fs::rename(&was, &to)?;
                    said.push(format!("mod mudou de pasta: {key}/{name}"));
                    continue;
                }
                _ => {}
            }
            if is_ours && own.is_some() {
                std::fs::remove_file(&was)?;
                said.push(format!("mod saiu da pasta do jogo: {name}"));
            }
        }
        // the folders that leaves w/ nothing in them, a folder w/ something stays by itself
        for name in ["romfs/Layout/msgWin", "romfs/Layout/selWin", "romfs/Layout/Menu", "romfs/Layout/Title", "romfs/Layout", "romfs", ""] {
            // (an emulator falls over when told to remove one that isn't there)
            let left = self.place.join(TITLE).join(name);
            if left.is_dir() {
                let _ = std::fs::remove_dir(left);
            }
        }
        Ok(said)
    }
}

/// what's laid over the title by these: each file and how long it is, the same wherever it comes from
pub fn signature(folders: &[PathBuf]) -> String {
    fn walk(root: &Path, at: &Path, all: &mut BTreeMap<String, u64>) {
        for entry in std::fs::read_dir(at).into_iter().flatten().flatten() {
            let (path, Ok(about)) = (entry.path(), entry.metadata()) else { continue };
            if about.is_dir() {
                walk(root, &path, all);
            } else {
                all.insert(path.strip_prefix(root).unwrap_or(&path).to_string_lossy().replace('\\', "/"), about.len());
            }
        }
    }
    let mut all = BTreeMap::new();
    for folder in folders {
        for part in ["romfs", "romfs_ext"] {
            walk(folder, &folder.join(part), &mut all);
        }
    }
    all.into_iter().map(|(name, size)| format!("{name} {size}\n")).collect()
}

const SEAL: &[u8] = b"FLMODS1\0";
/// a kept state says at its end what was laid over the title, the title hangs when that's something else. What reads the state
/// doesn't look past its own end
pub fn seal(state: &mut Vec<u8>, signature: &str) {
    state.extend(signature.as_bytes());
    state.extend((signature.len() as u32).to_le_bytes());
    state.extend(SEAL);
}
/// none in a state from b4 there were seals
pub fn sealed(state: &[u8]) -> Option<&str> {
    let rest = state.strip_suffix(SEAL)?;
    let (rest, size) = rest.split_at_checked(rest.len().checked_sub(4)?)?;
    let size = u32::from_le_bytes(size.try_into().ok()?) as usize;
    std::str::from_utf8(&rest[rest.len().checked_sub(size)?..]).ok()
}

/// one of ours from an earlier version: as long, and only a few numbers in it moved. Anything else is the player's
fn older(there: &[u8], ours: &[u8]) -> bool {
    there.len() == ours.len() && (1..=64).contains(&there.iter().zip(ours).filter(|(a, b)| a != b).count())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("acnl-mods-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        root
    }
    fn put(root: &Path, path: &str, data: &[u8]) {
        let to = root.join("mods").join(path);
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::write(to, data).unwrap();
    }

    #[test]
    fn switches_are_kept_and_folders_follow() {
        let root = root("a");
        let mut extras = Extras::new(&root);
        assert_eq!((extras.list().len(), extras.folders().len()), (0, 0));
        put(&root, "Traducao/romfs/a.bin", b"a");
        put(&root, "Traducao/mod.txt", "\u{FEFF}nome = Tradução\r\nautor=Fulano\r\n".as_bytes());
        put(&root, "vazio/leia.txt", b"");
        put(&root, "0004000000086300/romfs/b.bin", b"b");
        put(&root, "fallenleaf-logo/romfs/Layout/Title/opng_titl.arc", b"c");
        let list = extras.list();
        assert_eq!((list[0].name.as_str(), list[0].who.as_str(), list[0].on), ("Tradução", "Fulano", true));
        assert_eq!((list[1].key.as_str(), list.len()), (TITLE, 2));
        let names = |extras: &Extras| extras.folders().iter().map(|at| at.file_name().unwrap().to_str().unwrap().to_owned()).collect::<Vec<_>>();
        assert_eq!(names(&extras), ["fallenleaf-logo", "Traducao", TITLE]);
        extras.turn("Traducao").unwrap();
        // ours stay on, even when an earlier version wrote them down as off
        std::fs::write(root.join("mods").join(OFF), "Traducao\nfallenleaf-logo\nrelogio\n").unwrap();
        let mut again = Extras::new(&root);
        assert_eq!((again.on("Traducao"), names(&again)), (false, vec!["fallenleaf-logo".to_owned(), TITLE.to_owned()]));
        again.turn("Traducao").unwrap();
        assert_eq!(names(&Extras::new(&root)), ["fallenleaf-logo", "Traducao", TITLE]);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_state_knows_its_mods() {
        let root = root("c");
        put(&root, "0004000000086300/romfs/Layout/Title/opng_titl.arc", b"logo");
        let old = Extras::new(&root);
        let was = signature(&old.folders());
        old.settle(&[]).unwrap();
        // moved to a folder of its own it's still the same to the title
        assert_eq!((signature(&old.folders()), signature(&old.before())), (was.clone(), was.clone()));
        put(&root, "Traducao/romfs/a.bin", b"a");
        let mut now = Extras::new(&root);
        assert_ne!(signature(&now.folders()), was);
        assert_eq!(signature(&now.before()), was);
        now.turn("Traducao").unwrap();
        assert_eq!(signature(&now.folders()), was);
        for text in [was.as_str(), ""] {
            let mut state = b"the state".to_vec();
            assert_eq!(sealed(&state), None);
            seal(&mut state, text);
            assert_eq!((sealed(&state), &state[..9]), (Some(text), &b"the state"[..]));
        }
        assert_eq!((sealed(b""), sealed(SEAL), sealed(b"\xff\xff\xff\xffFLMODS1\0")), (None, None, None));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn our_files_leave_the_titles_folder_and_no_others_do() {
        let logo = "0004000000086300/romfs/Layout/Title/opng_titl.arc";
        // built w/ them: the same or an older one goes, the player's own stays
        let root = root("b");
        put(&root, logo, b"xxxxxxx1");
        put(&root, "0004000000086300/romfs/Layout/msgWin/msg_win.arc", b"another's, longer");
        let extras = Extras::new(&root);
        let ours = [("Layout/Title/opng_titl.arc".to_owned(), &b"xxxxxxx2"[..]), ("Layout/msgWin/msg_win.arc".to_owned(), &b"balloon"[..])];
        extras.settle(&ours).unwrap();
        let there = |path: &str| std::fs::read(root.join("mods").join(path)).ok();
        assert_eq!((there(logo), there("fallenleaf-logo/romfs/Layout/Title/opng_titl.arc").as_deref()), (None, Some(&b"xxxxxxx2"[..])));
        assert_eq!(there("0004000000086300/romfs/Layout/msgWin/msg_win.arc").as_deref(), Some(&b"another's, longer"[..]));
        assert_eq!(there("fallenleaf-balao/romfs/Layout/msgWin/msg_win.arc").as_deref(), Some(&b"balloon"[..]));
        assert!(extras.settle(&ours).unwrap().is_empty());
        std::fs::remove_dir_all(&root).unwrap();
        // built w/o: they move, and the empty folder goes
        put(&root, logo, b"logo");
        Extras::new(&root).settle(&[]).unwrap();
        assert_eq!((there("fallenleaf-logo/romfs/Layout/Title/opng_titl.arc").as_deref(), root.join("mods").join(TITLE).exists()), (Some(&b"logo"[..]), false));
        std::fs::remove_dir_all(root).unwrap();
    }
}
