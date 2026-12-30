use crate::policy::{Profile, Recipe};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Quality {
    High,
    #[default]
    Balanced,
    Small,
}

impl Quality {
    pub const ALL: [Self; 3] = [Self::High, Self::Balanced, Self::Small];

    pub fn argument(self) -> &'static str {
        match self {
            Self::High => "high",
            Self::Balanced => "balanced",
            Self::Small => "small",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::High => "High quality",
            Self::Balanced => "Balanced",
            Self::Small => "Smaller",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value {
            "high" => Self::High,
            "small" => Self::Small,
            _ => Self::Balanced,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub automatic: bool,
    pub collect: bool,
    pub copy_back: bool,
    pub motion: bool,
    pub quality: Quality,
    pub profile: Profile,
    pub presets: Vec<Profile>,
    pub replace: String,
    pub exclusions: String,
    pub recover: bool,
    pub notify: bool,
    pub watch: PathBuf,
    pub shortcut: bool,
    pub dock_right: bool,
    pub retain_hours: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            automatic: true,
            collect: false,
            copy_back: true,
            motion: true,
            quality: Quality::default(),
            profile: Profile::default(),
            presets: vec![],
            replace: String::new(),
            exclusions: String::new(),
            recover: false,
            notify: false,
            watch: PathBuf::new(),
            shortcut: true,
            dock_right: true,
            retain_hours: 24,
        }
    }
}

impl Settings {
    fn support() -> io::Result<PathBuf> {
        let home = std::env::var_os("HOME").ok_or(io::ErrorKind::NotFound)?;
        Ok(PathBuf::from(home).join("Library/Application Support"))
    }

    // Publish both files together on first launch. Never overwrite a new
    // profile or re-import a recovery list the user already dismissed.
    fn import_previous(support: &Path) -> io::Result<()> {
        let destination = support.join("RustyClipper");
        let mut previous = support.join("BloodyClipper");
        if !previous.join("settings").try_exists()? {
            previous = support.join("Blooddrop");
        }
        if destination.try_exists()? || !previous.join("settings").try_exists()? {
            return Ok(());
        }
        let settings = fs::read_to_string(previous.join("settings"))?;
        let staging = tempfile::tempdir_in(support)?;
        let copy = |name: &str, data: &[u8]| -> io::Result<()> {
            let mut file = tempfile::NamedTempFile::new_in(staging.path())?;
            file.write_all(data)?;
            file.persist(staging.path().join(name))?;
            Ok(())
        };
        copy("settings", settings.as_bytes())?;
        let pending = previous.join("pending.json");
        if Self::parse(&settings).recover && pending.try_exists()? {
            copy("pending.json", &fs::read(pending)?)?;
        }
        fs::rename(staging.path(), destination)
    }

    fn parse(data: &str) -> Self {
        if let Ok(s) = serde_json::from_str(data) {
            return s;
        }
        let mut s = Self::default();
        for (key, value) in data.lines().filter_map(|l| l.split_once('=')) {
            match key {
                "automatic" => s.automatic = value == "true",
                "collect" => s.collect = value == "true",
                "copy_back" => s.copy_back = value == "true",
                "motion" => s.motion = value == "true",
                "quality" => s.quality = Quality::parse(value),
                _ => {}
            }
        }
        s
    }

    pub fn file(name: &str) -> io::Result<PathBuf> {
        Ok(Self::support()?.join("RustyClipper").join(name))
    }
    pub fn recipe(&self) -> Recipe {
        let mut r = self.profile.recipe.clone();
        r.quality = self.quality;
        r.batch_limits = self.profile.limits.clone();
        r.target = crate::policy::strictest(r.target, self.profile.limits.each());
        r
    }
    fn serialize(&self) -> String {
        serde_json::to_string_pretty(self).expect("settings are serializable")
    }

    pub fn load() -> Self {
        if let Err(err) = Self::support().and_then(|dir| Self::import_previous(&dir)) {
            eprintln!("Could not import previous settings: {err}");
        }
        Self::file("settings")
            .and_then(fs::read_to_string)
            .map(|data| Self::parse(&data))
            .unwrap_or_default()
    }

    pub fn save(&self) -> io::Result<()> {
        let path = Self::file("settings")?;
        let dir = path.parent().unwrap();
        fs::create_dir_all(dir)?;
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        file.write_all(self.serialize().as_bytes())?;
        file.persist(path)?;
        Ok(())
    }
}

#[test]
fn imports_preferences_once_and_respects_the_recovery_switch() {
    for recover in [true, false] {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join("Blooddrop");
        let new = dir.path().join("RustyClipper");
        fs::create_dir(&old).unwrap();
        let original = Settings {
            recover,
            automatic: false,
            presets: vec![Profile::default()],
            ..Default::default()
        };
        fs::write(old.join("settings"), original.serialize()).unwrap();
        fs::write(old.join("pending.json"), "[]").unwrap();
        Settings::import_previous(dir.path()).unwrap();
        assert_eq!(
            fs::read_to_string(new.join("settings")).unwrap(),
            original.serialize()
        );
        assert_eq!(new.join("pending.json").exists(), recover);
        if recover {
            fs::remove_file(new.join("pending.json")).unwrap();
        }
        fs::write(new.join("settings"), "{}").unwrap();
        Settings::import_previous(dir.path()).unwrap();
        assert_eq!(fs::read_to_string(new.join("settings")).unwrap(), "{}");
        assert!(!new.join("pending.json").exists());
        assert_eq!(
            fs::read_to_string(old.join("settings")).unwrap(),
            original.serialize()
        );
        assert!(old.join("pending.json").exists());
    }
}

#[test]
fn roundtrip_preserves_manual_mode_and_handles_unknown_settings() {
    let settings = Settings {
        automatic: false,
        quality: Quality::Small,
        ..Default::default()
    };
    assert_eq!(Settings::parse(&settings.serialize()), settings);
    assert!(!Settings::parse("collect=invalid\nfuture=anything").collect);
}
