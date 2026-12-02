use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum SkinSource {
    Builtin,
    User,
}

#[derive(Debug, Clone, Serialize)]
pub struct SkinInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: Option<String>,
    pub description: Option<String>,
    /// URL-путь до корня скина: "bin/skins/dentor-default" или "skins/dentor-neon"
    pub path: String,
    pub source: SkinSource,
    pub kinds: Vec<KindInfo>,
}

#[derive(Debug, Clone, Serialize)]
pub struct KindInfo {
    pub kind: String,
    pub variants: Vec<VariantInfo>,
}

#[derive(Debug, Clone, Serialize)]
pub struct VariantInfo {
    pub name: String,
    /// Полный URL-путь до папки варианта (без /overlay.html):
    /// "bin/skins/dentor-default/outro/default"
    pub path: String,
}

/// Плоский список для старого UI (dropdown'ы по kinds).
/// В новой архитектуре UI перейдёт на get_skins, но пока пусть работает.
#[derive(Debug, Clone, Serialize)]
pub struct TemplateInfo {
    pub name: String,
    pub kind: String,
    pub path: String,
}

#[derive(Debug, Deserialize)]
struct SkinManifest {
    id: String,
    name: String,
    version: String,
    #[serde(default)]
    author: Option<String>,
    #[serde(default)]
    description: Option<String>,
}

pub fn scan_skins(bin_skins_dir: &Path, user_skins_dir: &Path) -> Vec<SkinInfo> {
    let mut out = Vec::new();
    scan_skins_in(bin_skins_dir, "bin/skins", SkinSource::Builtin, &mut out);
    scan_skins_in(user_skins_dir, "skins", SkinSource::User, &mut out);
    dedupe_by_id(&mut out);
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

fn scan_skins_in(dir: &Path, url_prefix: &str, source: SkinSource, out: &mut Vec<SkinInfo>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_dir() {
            continue;
        }

        let skin_json = p.join("skin.json");
        if !skin_json.is_file() {
            continue;
        }

        let Ok(content) = std::fs::read_to_string(&skin_json) else { continue };
        let Ok(m) = serde_json::from_str::<SkinManifest>(&content) else {
            eprintln!("[skins] Invalid skin.json in {}", p.display());
            continue;
        };

        let folder_name = entry.file_name().to_string_lossy().to_string();
        if folder_name != m.id {
            eprintln!(
                "[skins] Warning: folder name '{}' != skin.json id '{}' in {}",
                folder_name,
                m.id,
                p.display()
            );
        }

        let kinds = scan_kinds(&p, url_prefix, &folder_name);

        out.push(SkinInfo {
            id: m.id,
            name: m.name,
            version: m.version,
            author: m.author,
            description: m.description,
            path: format!("{}/{}", url_prefix, folder_name),
            source,
            kinds,
        });
    }
}

fn scan_kinds(skin_dir: &Path, url_prefix: &str, skin_folder: &str) -> Vec<KindInfo> {
    let mut kinds = Vec::new();
    let Ok(entries) = std::fs::read_dir(skin_dir) else { return kinds; };
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_dir() { continue; }
        let kind_name = entry.file_name().to_string_lossy().to_string();
        if kind_name == "shared" { continue; }

        // Плоская: <kind>/overlay.html
        if p.join("overlay.html").is_file() {
            kinds.push(KindInfo {
                kind: kind_name.clone(),
                variants: vec![VariantInfo {
                    name: String::new(),
                    path: format!("{}/{}/{}", url_prefix, skin_folder, kind_name),
                }],
            });
            continue;
        }

        // Вложенная: <kind>/<variant>/overlay.html
        let Ok(v_entries) = std::fs::read_dir(&p) else { continue };
        let mut variants = Vec::new();
        for v_entry in v_entries.flatten() {
            let vp = v_entry.path();
            if !vp.is_dir() { continue; }
            if !vp.join("overlay.html").is_file() { continue; }
            let v_name = v_entry.file_name().to_string_lossy().to_string();
            variants.push(VariantInfo {
                name: v_name.clone(),
                path: format!("{}/{}/{}/{}", url_prefix, skin_folder, kind_name, v_name),
            });
        }
        if !variants.is_empty() {
            variants.sort_by(|a, b| a.name.cmp(&b.name));
            kinds.push(KindInfo { kind: kind_name, variants });
        }
    }
    kinds.sort_by(|a, b| a.kind.cmp(&b.kind));
    kinds
}

fn dedupe_by_id(list: &mut Vec<SkinInfo>) {
    let mut seen = std::collections::HashSet::new();
    let mut keep = vec![true; list.len()];
    for i in (0..list.len()).rev() {
        if !seen.insert(list[i].id.clone()) {
            keep[i] = false;
        }
    }
    let mut iter = keep.into_iter();
    list.retain(|_| iter.next().unwrap_or(true));
}

/// Плоский список для совместимости со старым UI.
pub fn scan_all(bin_dir: &Path, user_skins_dir: &Path) -> Vec<TemplateInfo> {
    let bin_skins = bin_dir.join("skins");
    let skins = scan_skins(&bin_skins, user_skins_dir);
    let mut out = Vec::new();
    for skin in &skins {
        for kind in &skin.kinds {
            for v in &kind.variants {
                out.push(TemplateInfo {
                    name: if kind.variants.len() == 1 {
                        format!("{} · {}", skin.name, kind.kind)
                    } else {
                        format!("{} · {} · {}", skin.name, kind.kind, v.name)
                    },
                    kind: kind.kind.clone(),
                    path: v.path.clone(),
                });
            }
        }
    }
    out.sort_by(|a, b| a.kind.cmp(&b.kind).then(a.name.cmp(&b.name)));
    out
}