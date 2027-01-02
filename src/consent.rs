use std::{fs, io, path::Path};

pub const RULES: &str = "Only download media you own or have permission to save. Follow each platform’s terms and respect copyright, privacy and access restrictions.\n\nA public link or credit alone doesn’t grant permission. Check your rights to the video, music, images and captions before sharing or monetizing them. Never pass off another creator’s work as your own.";
pub const NOTICE: &str = "Your agreement is saved only in this app profile on this device.";
pub const ERROR: &str = "Could not save your agreement. Check your app folder permissions and available disk space, then try again.";
pub const TITLE: &str = "Responsible use";
pub const EXIT: &str = "Decline and exit";
pub const ACCEPT: &str = "I agree and continue";
pub const PRIMARY: u32 = 0x2455d6;

pub struct Colors {
    pub panel: u32,
    pub text: u32,
    pub note: u32,
    pub secondary: u32,
}

pub fn colors(dark: bool) -> Colors {
    if dark {
        Colors {
            panel: 0x172338,
            text: 0xf3f7ff,
            note: 0xc3d3ee,
            secondary: 0x344966,
        }
    } else {
        Colors {
            panel: 0xffffff,
            text: 0x192f50,
            note: 0x455b78,
            secondary: 0xe7eef9,
        }
    }
}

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
    fn agreement_contrast() {
        fn luminance(c: u32) -> f64 {
            let channel = |shift: u32| {
                let v = ((c >> shift) & 255) as f64 / 255.0;
                if v <= 0.04045 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
        }
        for c in [colors(true), colors(false)] {
            for (fg, bg) in [
                (c.text, c.panel),
                (c.note, c.panel),
                (c.text, c.secondary),
                (0xffffff, PRIMARY),
            ] {
                let (x, y) = (luminance(fg), luminance(bg));
                assert!((x.max(y) + 0.05) / (x.min(y) + 0.05) >= 4.5);
            }
        }
    }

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
