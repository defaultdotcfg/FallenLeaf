//! saves side by side: the first profile is the `user` folder as it always was, others have a folder each. Nothing here
//! is ever thrown away, what makes room goes to the backups
use crate::save::{Bag, Clothes, Looks, Resident, Save, FILE};
use std::path::{Path, PathBuf};

const TITLE: &str = "0004000000086300";
/// what of `user` is the save, the rest is photos
const PARTS: [&str; 2] = ["savedata", "extdata"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    /// holds `user`, and the kept states
    pub dir: PathBuf,
    /// none for the first one
    pub number: Option<u32>,
    pub residents: Vec<Resident>,
    /// the numbers of those who live in the town
    pub villagers: Vec<u16>,
    /// why its save can't be read
    pub trouble: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Backup {
    pub dir: PathBuf,
    pub name: String,
    pub residents: Vec<Resident>,
}

pub struct Shelf {
    root: PathBuf,
}

type Done<T> = Result<T, String>;

fn said(what: &'static str, path: &Path) -> impl Fn(std::io::Error) -> String {
    let (what, path) = (crate::words::t(what), path.display().to_string());
    move |error| crate::words::tf("não consegui {0} {1}: {2}", &[&what, &path, &error])
}

/// how many files went, each read back and compared
fn copy(from: &Path, to: &Path) -> Done<u32> {
    std::fs::create_dir_all(to).map_err(said("criar", to))?;
    let mut count = 0;
    for entry in std::fs::read_dir(from).map_err(said("abrir", from))? {
        let entry = entry.map_err(said("ler", from))?;
        let (source, target) = (entry.path(), to.join(entry.file_name()));
        if source.is_dir() {
            count += copy(&source, &target)?;
        } else {
            let bytes = std::fs::read(&source).map_err(said("ler", &source))?;
            std::fs::write(&target, &bytes).map_err(said("gravar", &target))?;
            if std::fs::read(&target).map_err(said("reler", &target))? != bytes {
                return Err(crate::words::tf("{0} não ficou igual ao original", &[&target.display()]));
            }
            count += 1;
        }
    }
    Ok(count)
}

fn residents(user: &Path) -> Done<(Vec<Resident>, Vec<u16>)> {
    let file = user.join("savedata").join(TITLE).join(FILE);
    match std::fs::read(&file) {
        Ok(bytes) => Save::read(bytes).map(|save| (save.residents(), save.villagers())),
        // not played yet
        Err(error) if error.kind() == std::io::ErrorKind::NotFound || !file.exists() => Ok(Default::default()),
        Err(error) => Err(said("ler", &file)(error)),
    }
}

impl Profile {
    pub fn user(&self) -> PathBuf {
        self.dir.join("user")
    }

    fn at(dir: PathBuf, number: Option<u32>) -> Profile {
        let ((residents, villagers), trouble) = match residents(&dir.join("user")) {
            Ok(residents) => (residents, None),
            Err(error) => (Default::default(), Some(error)),
        };
        Profile { dir, number, residents, villagers, trouble }
    }

    /// whether there is anything to keep
    pub fn played(&self) -> bool {
        PARTS.iter().any(|part| filled(&self.user().join(part)))
    }
}

/// a file anywhere below
fn filled(dir: &Path) -> bool {
    std::fs::read_dir(dir).is_ok_and(|entries| entries.flatten().any(|entry| !entry.path().is_dir() || filled(&entry.path())))
}

impl Shelf {
    pub fn new(root: impl Into<PathBuf>) -> Shelf {
        Shelf { root: root.into() }
    }

    pub fn profiles(&self) -> Vec<Profile> {
        let mut numbers: Vec<u32> = std::fs::read_dir(self.root.join("perfis"))
            .map(|entries| entries.flatten().filter_map(|entry| entry.file_name().to_str()?.parse().ok()).collect())
            .unwrap_or_default();
        numbers.sort_unstable();
        std::iter::once(Profile::at(self.root.clone(), None)).chain(numbers.into_iter().map(|number| Profile::at(self.root.join("perfis").join(number.to_string()), Some(number)))).collect()
    }

    /// an empty one, the title makes its town the first time
    pub fn create(&self) -> Done<u32> {
        let number = self.profiles().iter().filter_map(|profile| profile.number).max().unwrap_or(1) + 1;
        let dir = self.root.join("perfis").join(number.to_string()).join("user");
        std::fs::create_dir_all(&dir).map_err(said("criar", &dir))?;
        Ok(number)
    }

    /// a copy of the profile's save under the backups; `stamp` is the time now, `why` tells them apart
    pub fn back_up(&self, profile: &Profile, stamp: &str, why: &str) -> Done<PathBuf> {
        if !profile.played() {
            return Err("este perfil ainda não tem save".into());
        }
        let who = profile.number.map_or("perfil1".to_owned(), |number| format!("perfil{number}"));
        let name = format!("{stamp}_{who}_{why}");
        let dir = (1..100)
            .map(|n| self.root.join("backups").join(if n == 1 { name.clone() } else { format!("{name}-{n}") }))
            .find(|dir| !dir.exists())
            .ok_or("há backups demais com esta hora")?;
        // till it's whole it has another name, a copy cut short is no backup
        let part = self.root.join("backups").join(format!("{}.incompleto", dir.file_name().and_then(|name| name.to_str()).unwrap_or("backup")));
        let _ = std::fs::remove_dir_all(&part);
        for name in PARTS {
            let from = profile.user().join(name);
            if from.is_dir() {
                copy(&from, &part.join(name))?;
            }
        }
        std::fs::rename(&part, &dir).map_err(said("terminar", &dir))?;
        Ok(dir)
    }

    /// the newest first
    pub fn backups(&self) -> Vec<Backup> {
        let mut all: Vec<Backup> = std::fs::read_dir(self.root.join("backups"))
            .map(|entries| {
                entries
                    .flatten()
                    .filter_map(|entry| Some((entry.path(), entry.file_name().to_str()?.to_owned())))
                    .filter(|(dir, name)| dir.is_dir() && !name.ends_with(".incompleto"))
                    .filter_map(|(dir, name)| Some(Backup { residents: residents(&dir).ok()?.0, dir, name }))
                    .collect()
            })
            .unwrap_or_default();
        all.sort_by(|a, b| b.name.cmp(&a.name));
        all
    }

    /// gone for good, nothing but a folder right in the backups ever is
    pub fn discard(&self, backup: &Backup) -> Done<()> {
        if backup.dir.parent() != Some(&self.root.join("backups")) || backup.dir.file_name().is_none() {
            return Err("isso não é um backup".into());
        }
        // cut short it's no longer in the list, half a backup would look like one
        let going = self.root.join("backups").join(format!("{}.incompleto", backup.name));
        std::fs::rename(&backup.dir, &going).map_err(said("apagar", &backup.dir))?;
        std::fs::remove_dir_all(&going).map_err(said("apagar", &going))
    }

    /// a backup's save in the profile's place, what was there is backed up b4
    pub fn restore(&self, profile: &Profile, backup: &Backup, stamp: &str) -> Done<()> {
        if profile.played() {
            self.back_up(profile, stamp, "antes-de-restaurar")?;
        }
        let user = profile.user();
        // the copy is whole b4 anything moves
        let new = user.join("restaurando");
        let _ = std::fs::remove_dir_all(&new);
        for part in PARTS {
            if backup.dir.join(part).is_dir() {
                copy(&backup.dir.join(part), &new.join(part))?;
            }
        }
        self.exchange(profile, &new)
    }

    /// a save made here into a profile's place, or a new one's; what was there is backed up b4. The profile's number
    pub fn found(&self, profile: Option<&Profile>, save: &[u8], friends: &[u8], format: &[u8], stamp: &str) -> Done<Option<u32>> {
        Save::read(save.to_vec())?;
        let profile = match profile {
            Some(profile) => profile.clone(),
            None => {
                let number = self.create()?;
                Profile::at(self.root.join("perfis").join(number.to_string()), Some(number))
            }
        };
        if profile.played() {
            self.back_up(&profile, stamp, "antes-de-restaurar")?;
        }
        let new = profile.user().join("restaurando");
        let _ = std::fs::remove_dir_all(&new);
        let dir = new.join("savedata").join(TITLE);
        std::fs::create_dir_all(&dir).map_err(said("criar", &dir))?;
        for (file, bytes) in [(dir.join(FILE), save), (dir.join("friend1.dat"), friends), (dir.join("updated.dat"), &[0; 40]), (new.join("savedata").join(format!("{TITLE}.format")), format)] {
            std::fs::write(&file, bytes).map_err(said("gravar", &file))?;
            if std::fs::read(&file).map_err(said("reler", &file))? != bytes {
                return Err(crate::words::tf("{0} não ficou como devia", &[&file.display()]));
            }
        }
        self.exchange(&profile, &new)?;
        Ok(profile.number)
    }

    /// what's in `new` for what the profile has, which is in a backup already
    fn exchange(&self, profile: &Profile, new: &Path) -> Done<()> {
        let user = profile.user();
        for part in PARTS {
            let (now, old) = (user.join(part), user.join(format!("{part}.antigo")));
            let _ = std::fs::remove_dir_all(&old);
            if now.exists() {
                std::fs::rename(&now, &old).map_err(said("mover", &now))?;
            }
            if new.join(part).exists() {
                if let Err(error) = std::fs::rename(new.join(part), &now) {
                    let _ = std::fs::rename(&old, &now);
                    return Err(said("trocar", &now)(error));
                }
            }
            // it's in the backup made above
            let _ = std::fs::remove_dir_all(&old);
        }
        let _ = std::fs::remove_dir_all(new);
        self.forget_states(profile);
        Ok(())
    }

    /// the kept states are of the save that was there, going back to one would undo the change
    fn forget_states(&self, profile: &Profile) {
        for name in ["estado.bin", "estado_anterior.bin"] {
            let file = profile.dir.join(name);
            let _ = std::fs::remove_file(file.with_extension("velho"));
            let _ = std::fs::rename(&file, file.with_extension("velho"));
        }
    }

    /// off the list, its save goes to the backups
    pub fn remove(&self, profile: &Profile, stamp: &str) -> Done<()> {
        let kept = if profile.played() { Some(self.back_up(profile, stamp, "apagado")?) } else { None };
        match profile.number {
            Some(_) if filled(&profile.user().join("sdmc")) && kept.is_none() => Err("este perfil tem fotos mas não tem save, copie as fotos antes".into()),
            Some(_) => {
                // its photos go along
                if let Some(kept) = kept.filter(|_| filled(&profile.user().join("sdmc"))) {
                    copy(&profile.user().join("sdmc"), &kept.join("sdmc"))?;
                }
                std::fs::remove_dir_all(&profile.dir).map_err(said("apagar", &profile.dir))
            }
            None => {
                for part in PARTS {
                    let dir = profile.user().join(part);
                    if dir.exists() {
                        std::fs::remove_dir_all(&dir).map_err(said("apagar", &dir))?;
                    }
                }
                self.forget_states(profile);
                Ok(())
            }
        }
    }

    /// a resident's new look into the save, backed up b4
    pub fn dress(&self, profile: &Profile, resident: usize, looks: Looks, woman: bool, clothes: Clothes, stamp: &str) -> Done<()> {
        self.rewrite(profile, stamp, "antes-do-visual", |save| save.dress(resident, looks, woman, clothes))
    }

    /// and what they have on them
    pub fn pack(&self, profile: &Profile, resident: usize, bag: &Bag, stamp: &str) -> Done<()> {
        self.rewrite(profile, stamp, "antes-dos-itens", |save| save.pack(resident, bag))
    }

    fn save(profile: &Profile) -> (PathBuf, Done<Save>) {
        let file = profile.user().join("savedata").join(TITLE).join(FILE);
        let save = std::fs::read(&file).map_err(said("ler", &file)).and_then(Save::read);
        (file, save)
    }

    /// what a resident has on them now
    pub fn bag(&self, profile: &Profile, resident: usize) -> Done<Bag> {
        Self::save(profile).1?.bag(resident).ok_or_else(|| "os Bells deste save não conferem".into())
    }

    /// the port's own folder, the title is there too
    pub fn root(&self) -> &Path {
        &self.root
    }

    fn rewrite(&self, profile: &Profile, stamp: &str, why: &str, change: impl FnOnce(&mut Save) -> Done<()>) -> Done<()> {
        let (file, save) = Self::save(profile);
        let mut save = save?;
        change(&mut save)?;
        self.back_up(profile, stamp, why)?;
        let new = file.with_extension("novo");
        std::fs::write(&new, save.bytes()).map_err(said("gravar", &new))?;
        if std::fs::read(&new).map_err(said("reler", &new))? != save.bytes() {
            return Err("o save novo não ficou como devia, nada foi trocado".into());
        }
        // (the card's file system doesn't rename onto a file)
        let old = file.with_extension("antigo");
        let _ = std::fs::remove_file(&old);
        std::fs::rename(&file, &old).map_err(said("mover", &file))?;
        if let Err(error) = std::fs::rename(&new, &file) {
            let _ = std::fs::rename(&old, &file);
            return Err(said("trocar", &file)(error));
        }
        let _ = std::fs::remove_file(&old);
        self.forget_states(profile);
        Ok(())
    }

    /// what a cut off change left half way is put right, b4 anything reads it
    pub fn mend(&self) {
        for profile in self.profiles() {
            let user = profile.user();
            for part in PARTS {
                let (now, old) = (user.join(part), user.join(format!("{part}.antigo")));
                if old.exists() && !now.exists() {
                    let _ = std::fs::rename(&old, &now);
                }
            }
            let file = user.join("savedata").join(TITLE).join(FILE);
            if !file.exists() && file.with_extension("antigo").exists() {
                let _ = std::fs::rename(file.with_extension("antigo"), &file);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shelf(name: &str) -> Option<(Shelf, PathBuf, Vec<u8>)> {
        let bytes = std::fs::read(std::env::var("SAVE").ok()?).unwrap();
        let root = std::env::temp_dir().join(format!("acnl-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let file = root.join("user/savedata").join(TITLE).join(FILE);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::create_dir_all(root.join("user/extdata/shared")).unwrap();
        std::fs::create_dir_all(root.join("user/sdmc/DCIM")).unwrap();
        std::fs::write(root.join("user/extdata/shared/x.dat"), b"extra").unwrap();
        std::fs::write(root.join("user/sdmc/DCIM/foto.jpg"), b"foto").unwrap();
        std::fs::write(&file, &bytes).unwrap();
        Some((Shelf::new(&root), file, bytes))
    }

    #[test]
    fn profiles_come_and_go_and_nothing_is_lost() {
        let Some((shelf, file, bytes)) = shelf("perfis") else { return };
        let first = shelf.profiles().remove(0);
        assert!(first.played() && first.residents.len() == 1);
        assert_eq!(shelf.create().unwrap(), 2);
        assert_eq!(shelf.create().unwrap(), 3);
        let all = shelf.profiles();
        assert_eq!(all.iter().map(|p| p.number).collect::<Vec<_>>(), [None, Some(2), Some(3)]);
        assert!(!all[1].played() && shelf.back_up(&all[1], "t", "manual").is_err());
        // the first one's save into the second
        shelf.back_up(&first, "2026-01-01", "manual").unwrap();
        shelf.restore(&all[1], &shelf.backups()[0], "2026-01-02").unwrap();
        assert_eq!(shelf.profiles()[1].residents, first.residents);
        assert_eq!(shelf.backups().len(), 1, "nothing was there to keep");
        std::fs::create_dir_all(all[1].user().join("sdmc")).unwrap();
        std::fs::write(all[1].user().join("sdmc/foto.jpg"), b"outra").unwrap();
        shelf.remove(&shelf.profiles()[1], "2026-01-03").unwrap();
        assert_eq!(std::fs::read(shelf.backups()[0].dir.join("sdmc/foto.jpg")).unwrap(), b"outra");
        assert_eq!(shelf.profiles().len(), 2);
        assert_eq!(shelf.backups().len(), 2);
        // the first one's folder stays, and its photos
        shelf.remove(&first, "2026-01-04").unwrap();
        assert!(!file.exists() && first.dir.join("user/sdmc/DCIM/foto.jpg").exists());
        let kept = shelf.backups();
        assert!(kept[0].name.contains("apagado"));
        shelf.restore(&shelf.profiles()[0], &kept[0], "2026-01-05").unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), bytes);
        assert_eq!(std::fs::read(first.dir.join("user/extdata/shared/x.dat")).unwrap(), b"extra");
        std::fs::remove_dir_all(first.dir).unwrap();
    }

    #[test]
    fn a_new_look_keeps_the_old_save() {
        let Some((shelf, file, bytes)) = shelf("visual") else { return };
        let first = shelf.profiles().remove(0);
        std::fs::write(first.dir.join("estado.bin"), b"estado").unwrap();
        shelf.dress(&first, 0, [1, 2, 3, 4, 5], true, [3, 1, 2], "2026-01-01").unwrap();
        assert!(shelf.profiles()[0].residents[0].woman);
        assert_eq!(shelf.profiles()[0].residents[0].clothes, [3, 1, 2]);
        assert_eq!(shelf.profiles()[0].residents[0].looks, [1, 2, 3, 4, 5]);
        assert!(!first.dir.join("estado.bin").exists() && first.dir.join("estado.velho").exists());
        assert_eq!(std::fs::read_dir(file.parent().unwrap()).unwrap().count(), 1);
        // back to how it was; the changed one is kept too
        shelf.restore(&first, &shelf.backups()[0], "2026-01-02").unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), bytes);
        assert_eq!(shelf.backups().len(), 2);
        // turned off in the middle of the change
        std::fs::rename(&file, file.with_extension("antigo")).unwrap();
        shelf.mend();
        assert_eq!(std::fs::read(&file).unwrap(), bytes);
        std::fs::write(&file, b"lixo").unwrap();
        assert!(shelf.profiles()[0].trouble.is_some() && shelf.dress(&first, 0, [0; 5], false, [0; 3], "t").is_err());
        std::fs::remove_dir_all(first.dir).unwrap();
    }
}
