#![allow(dead_code)] // Hub release data types copied below from the immutable v0.6.8 selector.
use serde::{Deserialize, Serialize};
use std::io::Read;
pub fn number(s: &str) -> Option<[u32; 3]> {
    if s.split('.').any(|p| {
        p.is_empty()
            || (p.len() > 1 && p.starts_with('0'))
            || !p.bytes().all(|b| b.is_ascii_digit())
    }) {
        return None;
    }
    let mut parts = s.split('.');
    let triplet = [
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    ];
    parts.next().is_none().then_some(triplet)
}
pub type Result<T> = std::result::Result<T, &'static str>;
pub const STOP: &str = "Загрузка отменена";
const OFFLINE: &str = "Нет соединения с GitHub";
const UNVERIFIED: &str = "Нет проверяемого пакета для этой версии";
const MAX_META: u64 = 4 * 1024 * 1024;
const MAX_SIZE: u64 = 512 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Channel {
    Stable,
    Preview,
    Rebuilt,
    Legacy,
    LegacyPack,
}
impl Channel {
    // A clean install uses the full current Path distribution. Its companion
    // installers in the same repository are still independently versioned.
    pub(crate) fn for_fresh_install(id: &str) -> Self {
        match id {
            "native.path" => Self::Rebuilt,
            "native.shell" => Self::Stable,
            _ => Self::Preview,
        }
    }
    // Both selectors resolve the same full Path installer. The old registration
    // needs a separate, interactive installation rather than a silent upgrade.
    pub(crate) fn for_installed_path(current_layout: bool) -> Self {
        if current_layout {
            Self::Rebuilt
        } else {
            Self::Legacy
        }
    }
}

// Only offer an explicit switch away from a recognised old installation.
pub(crate) fn path_switch_allowed(old: &str, old_is_full: bool, candidate: &str) -> bool {
    !old_is_full
        && number(old)
            .zip(number(candidate))
            .is_some_and(|(old, full)| full > old)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Target {
    pub id: String,
    pub version: String,
    pub channel: Channel,
}
impl Target {
    pub fn repo(&self) -> Result<&str> {
        match self.id.as_str() {
            "native.path" | "native.flow" | "native.pack" | "native.srez" | "native.clip"
            | "native.run" | "native.shell" | "native.hub" => Ok(&self.id[7..]),
            "native.peek" | "native.find" | "native.disk" => Ok("path"),
            _ => Err("Неизвестный компонент"),
        }
    }
    fn name(&self, v: &str) -> Result<String> {
        use Channel::*;
        Ok(match (self.repo()?, self.channel) {
            ("path", Preview) => {
                let app = match self.id.as_str() {
                    "native.peek" => "Peek",
                    "native.find" => "Find",
                    "native.disk" => "Disk",
                    _ => return Err(UNVERIFIED),
                };
                format!("{app}-Preview-Setup-{v}-x64.exe")
            }
            ("path", Rebuilt | Legacy) if self.id == "native.path" => {
                format!("Path-Rebuilt-Preview-Setup-{v}.exe")
            }
            ("run", Preview) => format!("Run-Preview-Setup-{v}-x64.exe"),
            ("pack", Preview | LegacyPack) => format!("Pack-Preview-Setup-{v}-x64.exe"),
            ("srez", Preview) => format!("Srez-Preview-Setup-{v}-x64.exe"),
            ("clip", Preview) => format!("Clip-Preview-Setup-{v}-x64.exe"),
            ("flow", Preview) => format!("Flow-Preview-Setup-{v}-x64.exe"),
            ("flow", Stable) => format!("Flow-Setup-{v}-x64.exe"),
            ("pack", Stable) => format!("Pack-Setup-{v}-x64.exe"),
            ("clip", Stable) => format!("Clip-Setup-{v}.exe"),
            ("srez", Stable) => format!("SrezSetup-{v}-x64.exe"),
            ("run", Stable) => format!("Run-Setup-{v}-x64.exe"),
            ("shell", Stable) => format!("ShellSetup-{v}-x64.exe"),
            ("hub", Stable) => format!("Hub-Setup-{v}-x64.exe"),
            ("hub", Preview) => format!("Hub-Preview-Setup-{v}-x64.exe"),
            _ => return Err(UNVERIFIED),
        })
    }
}
#[derive(Deserialize)]
struct Release {
    draft: bool,
    prerelease: bool,
    tag_name: String,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    name: String,
    id: u64,
    state: String,
    size: u64,
    digest: Option<String>,
}
#[derive(Clone, Debug, Serialize)]
pub struct Offer {
    #[serde(skip)]
    pub target: Target,
    #[serde(skip)]
    asset: u64,
    pub version: String,
    pub size: u64,
    pub migration: bool,
    pub fresh: bool,
    #[serde(skip)]
    pub sha256: String,
    #[serde(skip)]
    pub name: String,
}

#[cfg(all(test, windows))]
pub(crate) fn test_pack_offer(target: Target) -> Offer {
    Offer {
        target,
        version: "0.3.3".into(),
        asset: 1,
        size: 10,
        sha256: "0".repeat(64),
        name: "Pack-Preview-Setup-0.3.3-x64.exe".into(),
        migration: false,
        fresh: false,
    }
}
fn select(t: &Target, source: impl Read) -> Result<Option<Offer>> {
    let installed = number(&t.version).ok_or("Неизвестная версия")?;
    let mut raw = vec![];
    source
        .take(MAX_META + 1)
        .read_to_end(&mut raw)
        .map_err(|_| OFFLINE)?;
    if raw.len() as u64 > MAX_META {
        return Err("Слишком большой ответ GitHub");
    }
    let releases: Vec<Release> =
        serde_json::from_slice(&raw).map_err(|_| "Неверный ответ GitHub")?;
    let mut compatible = false;
    let mut best = None;
    let mut highest = installed;
    let mut incomplete = false;
    for r in releases {
        if r.draft || (r.prerelease && matches!(t.channel, Channel::Stable | Channel::LegacyPack)) {
            continue;
        }
        // Peek, Find and Disk have independent versions in the old shared release.
        let tools = matches!(t.id.as_str(), "native.peek" | "native.find" | "native.disk")
            && t.channel == Channel::Preview;
        let tag = if tools && r.tag_name != "v0.3.5" {
            r.tag_name.strip_prefix("light-v")
        } else {
            r.tag_name.strip_prefix('v')
        };
        let Some(tag) = tag.filter(|tag| number(tag).is_some()) else {
            continue;
        };
        let v = if tools {
            let prefix = t.name("")?.trim_end_matches("-x64.exe").to_owned();
            let mut versions = r.assets.iter().filter_map(|a| {
                a.name
                    .strip_prefix(&prefix)?
                    .strip_suffix("-x64.exe")
                    .filter(|v| number(v).is_some())
            });
            let Some(v) = versions.next() else { continue };
            if versions.next().is_some() {
                return Err(UNVERIFIED);
            }
            v.to_owned()
        } else {
            tag.to_owned()
        };
        let Some(parts) = number(&v) else { continue };
        // 0.3.2 is the first regular release of the SDK Pack installer whose
        // registration and install path are separate from Pack 0.1.0 (Inno).
        if t.channel == Channel::LegacyPack && parts < [0, 3, 2] {
            continue;
        }
        let name = t.name(&v)?;
        let mut assets = r.assets.into_iter().filter(|a| a.name == name);
        let Some(a) = assets.next() else { continue };
        compatible = true;
        if parts <= highest {
            continue;
        }
        highest = parts;
        best = None;
        incomplete = true;
        if assets.next().is_some()
            || a.id == 0
            || a.state != "uploaded"
            || !(1..=MAX_SIZE).contains(&a.size)
        {
            continue;
        }
        let Some(digest) = a
            .digest
            .as_deref()
            .and_then(|s| s.strip_prefix("sha256:"))
            .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        else {
            continue;
        };
        best = Some(Offer {
            target: t.clone(),
            version: v,
            asset: a.id,
            size: a.size,
            sha256: digest.to_ascii_lowercase(),
            name,
            migration: matches!(t.channel, Channel::Legacy | Channel::LegacyPack),
            fresh: t.version == "0.0.0",
        });
        incomplete = false;
    }
    if incomplete {
        return Err(UNVERIFIED);
    }
    if !compatible {
        return Err(if t.id == "native.path" {
            "На GitHub нет совместимого установщика Path"
        } else if t.id == "native.shell" {
            "Стабильный установщик Shell пока недоступен"
        } else {
            "Совместимый установщик не найден"
        });
    }
    Ok(best)
}

fn main() {
    use serde_json::{Value, json};
    let mut feed: Vec<Value> =
        serde_json::from_slice(include_bytes!("../../../qa-review/hub-snapshot.json")).unwrap();
    let next = json!({"tag_name":"v0.3.73","draft":false,"prerelease":false,"assets":[{"name":"Path-Rebuilt-Preview-Setup-0.3.73.exe","id":900001,"size":12345,"state":"uploaded","digest":format!("sha256:{}","1".repeat(64))},{"name":"Path-Rebuilt-Preview-Setup-0.3.73.exe.sha256","id":900002,"size":120,"state":"uploaded","digest":format!("sha256:{}","2".repeat(64))}]});
    feed.retain(|r| r["tag_name"] != "v0.3.73");
    feed.insert(0, next);
    let data = serde_json::to_vec(&feed).unwrap();
    for (version, channel, migration) in [
        ("0.0.0", Channel::for_fresh_install("native.path"), false),
        ("0.3.5", Channel::for_installed_path(false), true),
        ("0.3.71", Channel::for_installed_path(true), false),
        ("0.3.72", Channel::for_installed_path(true), false),
    ] {
        let t = Target {
            id: "native.path".into(),
            version: version.into(),
            channel,
        };
        let o = select(&t, data.as_slice()).unwrap().unwrap();
        assert_eq!(o.version, "0.3.73");
        assert_eq!(o.asset, 900001);
        assert_eq!(o.migration, migration);
        println!(
            "Hub .68: {version} -> {} migration={} fresh={}",
            o.name, o.migration, o.fresh
        );
    }
    let target = Target {
        id: "native.path".into(),
        version: "0.3.73".into(),
        channel: Channel::Rebuilt,
    };
    assert!(select(&target, data.as_slice()).unwrap().is_none());
    let mut group = json!({"tag_name":"light-v0.3.6","draft":false,"prerelease":false,"assets":[]});
    for (i, n) in ["Peek", "Find", "Disk"].iter().enumerate() {
        let id = format!("native.{}", n.to_lowercase());
        let target = Target {
            id: id.clone(),
            version: "0.1.0".into(),
            channel: Channel::for_fresh_install(&id),
        };
        let name = format!("{n}-Preview-Setup-0.1.1-x64.exe");
        for (off, suffix) in [(0, ""), (10, ".sha256")] {
            group["assets"].as_array_mut().unwrap().push(json!({"name":format!("{name}{suffix}"),"id":950101+i+off,"state":"uploaded","size":10,"digest":format!("sha256:{}","3".repeat(64))}));
        }
        let mut f = feed.clone();
        f.insert(0, group.clone());
        let input = serde_json::to_vec(&f).unwrap();
        let upgraded = select(&target, input.as_slice()).unwrap().unwrap();
        assert_eq!(upgraded.name, name);
        assert_eq!(upgraded.asset, 950101 + i as u64);
        assert!(
            select(
                &Target {
                    version: "0.1.1".into(),
                    ..target.clone()
                },
                input.as_slice()
            )
            .unwrap()
            .is_none()
        );
        let qa = group["assets"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| {
                let mut a = a.clone();
                a["name"] = json!(a["name"].as_str().unwrap().replace("-Preview-", "-QA-"));
                a
            })
            .collect::<Vec<_>>();
        let mut badfeed = feed.clone();
        badfeed.insert(
            0,
            json!({"tag_name":"light-v0.3.6","draft":false,"prerelease":false,"assets":qa}),
        );
        let old = serde_json::to_vec(&badfeed).unwrap();
        assert!(select(&target, old.as_slice()).unwrap().is_none());
        println!("Hub .68: {id} selects {name} once; rejects QA-only filename");
    }
    feed[0]["assets"][0]["digest"] = Value::Null;
    let data = serde_json::to_vec(&feed).unwrap();
    assert!(
        select(
            &Target {
                version: "0.3.72".into(),
                ..target
            },
            data.as_slice()
        )
        .is_err()
    );
    println!("Hub .68: same version ignored; missing server digest rejected even with .sha256");
}
