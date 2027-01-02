use std::{fs, io, path::Path};

pub const RULES: &str = "Only download media you own or have permission to save. Follow each platform’s terms and respect copyright, privacy and access restrictions.\n\nA public link or credit alone doesn’t grant permission. Check your rights to the video, music, images and captions before sharing or monetizing them. Never pass off another creator’s work as your own.";
pub const NOTICE: &str = "Your agreement is saved only in this app profile on this device.";
pub const ERROR: &str = "Could not save your agreement. Check your app folder permissions and available disk space, then try again.";
const FILE: &str = "responsible-use.txt";
const VERSION: &[u8] = b"agreed-v1";

pub fn accepted(dir: &Path) -> bool {
    dir.is_absolute() && fs::read(dir.join(FILE)).is_ok_and(|bytes| bytes == VERSION)
}

pub fn agree(dir: &Path) -> io::Result<()> {
    if !dir.is_absolute() {
        return Err(io::Error::other("Missing profile path"));
    }
    fs::create_dir_all(dir)?;
    fs::write(dir.join(FILE), VERSION)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn agreement_is_explicit_local_and_versioned() {
        let tmp = tempfile::tempdir().unwrap();
        let profile = tmp.path().join("profile");
        assert!(!accepted(&profile));
        assert!(!profile.exists());
        agree(&profile).unwrap();
        assert!(accepted(&profile));
        assert!(!accepted(tmp.path()));
        fs::write(profile.join(FILE), b"agreed-v0").unwrap();
        assert!(!accepted(&profile));
        assert!(agree(&profile.join(FILE)).is_err());
        assert!(!accepted(&profile));
        assert!(agree(Path::new("")).is_err());
    }
}
