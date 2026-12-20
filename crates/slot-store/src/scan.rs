use std::collections::{HashMap, HashSet};
use std::fmt;
use std::path::{Path, PathBuf};

use crate::gba::header_title_code;
use crate::platform::Platform;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Cart {
    pub platform: Platform,
    pub stem: String,
    pub rom: PathBuf,
    pub label: Option<PathBuf>,
    pub title: String,
    pub code: String,
    pub shell: Option<crate::ShellChoice>,
    /// Earns RetroAchievements offline, so the cart wears the seal. Set by the shelf.
    pub sealed: bool,
    pub tags: Vec<String>,
}

impl Cart {
    pub fn read_header(&mut self) {
        match self.platform.hardware() {
            Platform::Gba => {
                if let Some((title, code)) = header_title_code(&self.rom) {
                    self.title = title;
                    self.code = code;
                }
            }
            _ => {
                if let Some(title) = crate::gb::title(&self.rom) {
                    self.title = title;
                }
            }
        }
    }
}

#[derive(Debug)]
pub enum StoreError {
    Io(std::io::Error),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoreError::Io(e) => write!(f, "io: {e}"),
        }
    }
}

impl std::error::Error for StoreError {}

impl From<std::io::Error> for StoreError {
    fn from(e: std::io::Error) -> Self {
        StoreError::Io(e)
    }
}

pub fn scan(root: &Path) -> Result<Vec<Cart>, StoreError> {
    scan_of(root, &Platform::ALL)
}

pub fn scan_platform(root: &Path, platform: Platform) -> Result<Vec<Cart>, StoreError> {
    scan_of(root, &[platform])
}

const MAX_SCAN_DEPTH: usize = 16;

fn sorted_entries(dir: &Path, log_err: bool) -> Vec<(String, std::fs::DirEntry)> {
    let entries = match std::fs::read_dir(dir) {
        Ok(d) => d,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Vec::new(),
        Err(e) => {
            if log_err {
                eprintln!("slot: scan: {}: {e}", dir.display());
            }
            return Vec::new();
        }
    };
    let mut out: Vec<(String, std::fs::DirEntry)> = entries
        .filter_map(|e| {
            let e = e.ok()?;
            let name = e.file_name().into_string().ok()?;
            Some((name, e))
        })
        .collect();
    out.sort_by(|a, b| {
        a.0.to_lowercase()
            .cmp(&b.0.to_lowercase())
            .then_with(|| a.0.cmp(&b.0))
    });
    out
}

fn collect_subdir_roms(
    dir: &Path,
    platform: Platform,
    top_subfolder: &str,
    depth: usize,
    out: &mut Vec<(PathBuf, Option<String>)>,
) {
    if depth > MAX_SCAN_DEPTH {
        return;
    }
    for (name, entry) in sorted_entries(dir, false) {
        if name.starts_with('.') {
            continue;
        }
        let path = entry.path();
        if is_dir(&entry) {
            collect_subdir_roms(&path, platform, top_subfolder, depth + 1, out);
        } else if platform.accepts(&path) && is_file(&entry) {
            out.push((path, Some(top_subfolder.to_string())));
        }
    }
}

fn discover_platform_roms(
    platform_dir: &Path,
    platform: Platform,
) -> Vec<(PathBuf, Option<String>)> {
    let entries = sorted_entries(platform_dir, true);
    let mut out: Vec<(PathBuf, Option<String>)> = Vec::new();
    let mut subdirs: Vec<(String, PathBuf)> = Vec::new();
    for (name, entry) in entries {
        if name.starts_with('.') {
            continue;
        }
        let path = entry.path();
        if is_dir(&entry) {
            subdirs.push((name, path));
        } else if platform.accepts(&path) && is_file(&entry) {
            out.push((path, None));
        }
    }
    for (sub_name, sub_path) in subdirs {
        collect_subdir_roms(&sub_path, platform, &sub_name, 1, &mut out);
    }
    out
}

pub(crate) fn scan_folder_collections(root: &Path) -> Vec<(String, Vec<crate::Recent>)> {
    let mut merged: Vec<(String, Vec<crate::Recent>)> = Vec::new();
    for platform in Platform::ALL {
        let dir = root.join("Games").join(platform.dir_name());
        let mut by_folder: HashMap<String, (String, Vec<String>)> = HashMap::new();
        for (rom, top_subfolder) in discover_platform_roms(&dir, platform) {
            let Some(sub_name) = top_subfolder else {
                continue;
            };
            if sub_name.is_empty()
                || sub_name.starts_with('.')
                || sub_name.eq_ignore_ascii_case("order")
            {
                continue;
            }
            let Some(stem) = rom.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let key = sub_name.to_lowercase();
            let entry = by_folder
                .entry(key)
                .or_insert_with(|| (sub_name, Vec::new()));
            let stem_s = stem.to_string();
            if !entry.1.contains(&stem_s) {
                entry.1.push(stem_s);
            }
        }
        let mut folders: Vec<(String, Vec<String>)> = by_folder.into_values().collect();
        folders.sort_by(|a, b| {
            a.0.to_lowercase()
                .cmp(&b.0.to_lowercase())
                .then_with(|| a.0.cmp(&b.0))
        });
        for (name, mut stems) in folders {
            stems.sort_by_key(|s| sort_key(s));
            if stems.is_empty() {
                continue;
            }
            let key = name.to_lowercase();
            let bucket = match merged.iter().position(|(n, _)| n.to_lowercase() == key) {
                Some(idx) => &mut merged[idx].1,
                None => {
                    merged.push((name, Vec::new()));
                    &mut merged.last_mut().expect("just pushed").1
                }
            };
            for stem in stems {
                let game = crate::Recent { platform, stem };
                if !bucket.contains(&game) {
                    bucket.push(game);
                }
            }
        }
    }
    merged.retain(|(_, games)| !games.is_empty());
    merged
}

fn scan_of(root: &Path, platforms: &[Platform]) -> Result<Vec<Cart>, StoreError> {
    let read = |file: &str| std::fs::read_to_string(root.join(file)).unwrap_or_default();
    let shells = crate::cart_shell::layered(
        &read(crate::CART_SHELL_FILE),
        &read(crate::LABELS_SHELL_FILE),
    );
    let mut carts = Vec::new();
    for platform in platforms.iter().copied() {
        let dir = root.join("Games").join(platform.dir_name());
        let labels_dir = root.join("Labels").join(platform.dir_name());
        let labels = listing(&labels_dir);
        let mut sub_labels: HashMap<PathBuf, HashMap<String, String>> = HashMap::new();
        let mut seen_stems: HashSet<String> = HashSet::new();
        for (rom, _top_subfolder) in discover_platform_roms(&dir, platform) {
            let Some(stem) = rom.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            if !seen_stems.insert(stem.to_string()) {
                continue;
            }
            let label_key = format!("{stem}.png").to_lowercase();
            let mut label = labels.get(&label_key).map(|name| labels_dir.join(name));
            if label.is_none() {
                if let Some(rel_dir) = rom
                    .parent()
                    .and_then(|p| p.strip_prefix(&dir).ok())
                    .filter(|p| !p.as_os_str().is_empty())
                {
                    let nested_dir = labels_dir.join(rel_dir);
                    let map = sub_labels
                        .entry(rel_dir.to_path_buf())
                        .or_insert_with(|| listing(&nested_dir));
                    label = map.get(&label_key).map(|name| nested_dir.join(name));
                }
            }
            carts.push(Cart {
                platform,
                stem: stem.to_string(),
                title: String::new(),
                code: String::new(),
                shell: shells.get(&crate::cart_shell::key(stem)).copied(),
                tags: Vec::new(),
                label,
                rom,
                sealed: false,
            });
        }
    }
    carts.sort_by(|a, b| {
        (a.platform as u8, sort_key(&a.stem)).cmp(&(b.platform as u8, sort_key(&b.stem)))
    });
    tell_twins_apart(&mut carts);
    Ok(carts)
}

fn tell_twins_apart(carts: &mut [Cart]) {
    let mut twins: HashMap<(Platform, String), Vec<usize>> = HashMap::new();
    for (i, c) in carts.iter().enumerate() {
        twins
            .entry((c.platform, clean_label(&c.stem).to_lowercase()))
            .or_default()
            .push(i);
    }
    for group in twins.values().filter(|g| g.len() > 1) {
        let all: Vec<Vec<String>> = group.iter().map(|&i| label_tags(&carts[i].stem)).collect();
        for (&i, tags) in group.iter().zip(&all) {
            carts[i].tags = tags
                .iter()
                .filter(|t| !all.iter().all(|other| other.contains(t)))
                .cloned()
                .collect();
        }
    }
}

pub fn listing(dir: &Path) -> HashMap<String, String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return HashMap::new();
    };
    entries
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|name| !name.starts_with('.'))
        .map(|name| (name.to_lowercase(), name))
        .collect()
}

fn is_file(entry: &std::fs::DirEntry) -> bool {
    match entry.file_type() {
        Ok(t) if t.is_symlink() => entry.path().is_file(),
        Ok(t) => t.is_file(),
        Err(_) => false,
    }
}

pub(crate) fn is_dir(entry: &std::fs::DirEntry) -> bool {
    match entry.file_type() {
        Ok(t) if t.is_symlink() => entry.path().is_dir(),
        Ok(t) => t.is_dir(),
        Err(_) => false,
    }
}

pub fn sort_key(stem: &str) -> (u8, String) {
    (group_of(stem), stem.to_uppercase())
}

fn group_of(stem: &str) -> u8 {
    match stem.chars().find(|c| !c.is_whitespace()) {
        Some(c) if c.is_ascii_digit() => 0,
        Some(c) if c.is_alphabetic() => 1,
        _ => 2,
    }
}

pub fn initial(stem: &str) -> char {
    match group_of(stem) {
        1 => stem
            .chars()
            .find(|c| !c.is_whitespace())
            .and_then(|c| c.to_uppercase().next())
            .unwrap_or('#'),
        _ => '#',
    }
}

pub fn is_hidden(p: &Path) -> bool {
    p.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.starts_with('.'))
}

pub fn clean_label(stem: &str) -> String {
    let mut bare = String::with_capacity(stem.len());
    let mut depth = 0u32;
    for ch in stem.chars() {
        match ch {
            '(' | '[' | '（' | '【' => depth += 1,
            ')' | ']' | '）' | '】' => depth = depth.saturating_sub(1),
            _ if depth == 0 => bare.push(ch),
            _ => {}
        }
    }

    let mut out = String::with_capacity(bare.len());
    for word in bare.split_whitespace().filter(|w| *w != "-") {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    if out.is_empty() {
        stem.to_string()
    } else {
        out
    }
}

pub fn label_tags(stem: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0u32;
    let mut cur = String::new();
    for ch in stem.chars() {
        match ch {
            '(' | '[' | '（' | '【' => {
                depth += 1;
                if depth == 1 {
                    cur.clear();
                    continue;
                }
            }
            ')' | ']' | '）' | '】' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    let t = cur.trim();
                    if !t.is_empty() {
                        out.push(t.to_string());
                    }
                    continue;
                }
            }
            _ => {}
        }
        if depth >= 1 {
            cur.push(ch);
        }
    }
    out
}
