//! Reference images of a project: `DOCS/reference/CATEGORY/NAME.png`, and `NAME.tags` beside it with what is in
//! the picture. Files are all there is, so agents and people without AIDE find them too.

use crate::board;
use iced::advanced::image::Handle;
use image::{ImageDecoder, ImageReader, imageops::FilterType};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const KINDS: [&str; 4] = ["png", "jpg", "jpeg", "webp"];

#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub name: String,
    pub file: PathBuf,
    pub saved: Option<SystemTime>,
    /// What is in it, as in "robot, crane legs". Empty without any.
    pub tags: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Category {
    pub name: String,
    pub pictures: Vec<Picture>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Library {
    pub categories: Vec<Category>,
    /// Those without a category.
    pub loose: Vec<Picture>,
}

pub fn folder(root: &Path) -> PathBuf {
    board::file(root, "reference")
}

fn hidden(path: &Path) -> bool {
    path.file_name().is_none_or(|n| n.to_string_lossy().starts_with('.'))
}

fn kind(path: &Path) -> Option<&'static str> {
    let end = path.extension()?.to_str()?.to_lowercase();
    KINDS.into_iter().find(|k| *k == end)
}

/// A file for each image, so that agents who tag at the same time never write to the same one.
fn tags_file(image: &Path) -> PathBuf {
    image.with_extension("tags")
}

/// Tags the way they are kept: small letters, commas between them, none twice.
fn tidy(tags: &str) -> String {
    let mut all: Vec<String> = Vec::new();
    for tag in tags.split([',', ';', '\n']) {
        let tag = tag.split_whitespace().collect::<Vec<_>>().join(" ").trim_start_matches('#').trim().to_lowercase();
        if !tag.is_empty() && !all.contains(&tag) {
            all.push(tag);
        }
    }
    all.join(", ")
}

/// Gives an image these tags in place of those it had.
pub fn tag(image: &Path, tags: &str) -> Result<(), String> {
    let (file, tags) = (tags_file(image), tidy(tags));
    let wrong = |e| format!("Could not save the tags of {}: {e}", image.display());
    if tags.is_empty() {
        return if file.exists() { std::fs::remove_file(&file).map_err(wrong) } else { Ok(()) };
    }
    // Moved into place, so that the folder's time changes and an open window hears of it.
    let new = file.with_file_name(format!(".{}.{}", file.file_name().unwrap_or_default().to_string_lossy(), std::process::id()));
    std::fs::write(&new, tags + "\n").and_then(|()| std::fs::rename(&new, &file)).map_err(wrong)
}

/// For an image that is gone. Its tags go too, unless they are also those of one like `a.jpg` beside `a.png`.
fn untag(gone: &Path) -> Result<(), String> {
    let others = gone.file_stem().zip(gone.parent()).is_some_and(|(name, place)| pictures(place).iter().any(|p| p.name == name.to_string_lossy()));
    if others { Ok(()) } else { tag(gone, "") }
}

fn inside(folder: &Path) -> Vec<PathBuf> {
    let all = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path());
    let mut all: Vec<_> = all.filter(|p| !hidden(p)).collect();
    all.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
    all
}

fn pictures(folder: &Path) -> Vec<Picture> {
    let one = |file: PathBuf| {
        let name = file.file_stem()?.to_string_lossy().into_owned();
        let saved = std::fs::metadata(&file).ok().filter(|m| m.is_file())?.modified().ok();
        let tags = std::fs::read_to_string(tags_file(&file)).map(|t| tidy(&t)).unwrap_or_default();
        Some(Picture { name, file, saved, tags })
    };
    inside(folder).into_iter().filter(|p| kind(p).is_some()).filter_map(one).collect()
}

impl Library {
    pub fn load(root: &Path) -> Self {
        let place = folder(root);
        let category = |f: PathBuf| Category { name: f.file_name().unwrap_or_default().to_string_lossy().into_owned(), pictures: pictures(&f) };
        Self { categories: inside(&place).into_iter().filter(|p| p.is_dir()).map(category).collect(), loose: pictures(&place) }
    }

    /// Those of the project and those agents saved in their own copies of it, which are not accepted yet.
    pub fn everywhere(places: &[PathBuf]) -> Self {
        let mut all = places.iter().map(|p| Self::load(p));
        let mut library = all.next().unwrap_or_default();
        let add = |to: &mut Vec<Picture>, more: Vec<Picture>| {
            let new = more.into_iter().filter(|m| !to.iter().any(|p| p.file.file_name() == m.file.file_name())).collect::<Vec<_>>();
            to.extend(new);
        };
        for more in all {
            add(&mut library.loose, more.loose);
            for c in more.categories.into_iter().filter(|c| !c.pictures.is_empty()) {
                match library.categories.iter_mut().find(|old| old.name == c.name) {
                    Some(old) => add(&mut old.pictures, c.pictures),
                    None => library.categories.push(c),
                }
            }
        }
        library.categories.sort_by_key(|c| c.name.to_lowercase());
        library
    }

    pub fn category(&self, name: &str) -> Option<&Category> {
        self.categories.iter().find(|c| c.name == name)
    }

    /// "ui/header.png" and so on.
    pub fn files(&self) -> Vec<String> {
        let file = |p: &Picture| p.file.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let sorted = self.categories.iter().flat_map(|c| c.pictures.iter().map(move |p| format!("{}/{}", c.name, file(p))));
        sorted.chain(self.loose.iter().map(file)).collect()
    }
}

/// What an agent reads that looks for images. Without words: which there are, in short.
pub fn find(root: &Path, library: &Library, words: &[&str]) -> String {
    const MOST: usize = 40;
    let here = folder(root);
    let short = |p: &Picture| p.file.strip_prefix(&here).unwrap_or(&p.file).display().to_string();
    let all: Vec<(&str, &Picture)> = library.categories.iter().flat_map(|c| c.pictures.iter().map(|p| (c.name.as_str(), p))).chain(library.loose.iter().map(|p| ("", p))).collect();
    let cut = |list: Vec<String>, between: &str| {
        let more = if list.len() > MOST { format!("{between}and {} more", list.len() - MOST) } else { String::new() };
        list[..list.len().min(MOST)].join(between) + &more
    };
    if all.is_empty() {
        return "There are no reference images yet.".into();
    }
    if words.is_empty() {
        let categories = library.categories.iter().map(|c| format!("{} ({})", c.name, c.pictures.len())).collect();
        let mut used = std::collections::BTreeMap::<&str, usize>::new();
        all.iter().flat_map(|(_, p)| p.tags.split(", ")).filter(|t| !t.is_empty()).for_each(|t| *used.entry(t).or_default() += 1);
        let mut used: Vec<_> = used.into_iter().collect();
        used.sort_by_key(|u| std::cmp::Reverse(u.1));
        let without: Vec<_> = all.iter().filter(|(_, p)| p.tags.is_empty()).map(|(_, p)| short(p)).collect();
        let mut text = format!("{} images in {}\nCategories: {}", all.len(), here.display(), cut(categories, ", "));
        if !used.is_empty() {
            text += &format!("\nTags: {}", cut(used.into_iter().map(|(t, n)| format!("{t} ({n})")).collect(), ", "));
        }
        if !without.is_empty() {
            text += &format!("\n{} without tags: {}", without.len(), cut(without, ", "));
        }
        return text;
    }
    let words: Vec<String> = words.iter().flat_map(|w| w.split([' ', ','])).filter(|w| !w.is_empty()).map(str::to_lowercase).collect();
    let fits = |category: &str, p: &Picture| {
        let text = format!("{category}/{}/{}", p.name, p.tags).to_lowercase();
        // "robots" finds a robot.
        words.iter().filter(|w| text.contains(w.strip_suffix('s').filter(|o| o.len() > 2).unwrap_or(w))).count()
    };
    let scored: Vec<_> = all.iter().map(|(c, p)| (fits(c, p), *p)).collect();
    // All of the words, or else as many of them as any image has.
    let best = scored.iter().map(|s| s.0).max().unwrap_or(0);
    if best == 0 {
        return format!("No reference image has {} in its name, category or tags.", words.join(" or "));
    }
    let found = scored.into_iter().filter(|s| s.0 == best).map(|(_, p)| format!("{}: {}", short(p), if p.tags.is_empty() { "no tags" } else { &p.tags })).collect();
    format!("In {}:\n{}", here.display(), cut(found, "\n"))
}

/// Tags images as an agent asks for it: a file, its tags, the next file, its tags.
pub fn tag_all(library: &Library, pairs: &[&str]) -> Result<usize, String> {
    if pairs.is_empty() || !pairs.len().is_multiple_of(2) {
        return Err("Give a file and its tags: --tag CATEGORY/NAME.png \"robot, crane legs\"".into());
    }
    let mut all = Vec::new();
    for pair in pairs.chunks(2) {
        let named = |p: &&Picture| !pair[0].is_empty() && p.file == Path::new(pair[0]) || p.file.ends_with(pair[0].trim_start_matches("./"));
        let pictures = library.categories.iter().flat_map(|c| &c.pictures).chain(&library.loose);
        match pictures.filter(named).collect::<Vec<_>>()[..] {
            [one] => all.push((one.file.clone(), pair[1])),
            [] => return Err(format!("There is no reference image {}. Nothing was tagged.", pair[0])),
            _ => return Err(format!("More than one reference image is called {}. Give its category too. Nothing was tagged.", pair[0])),
        }
    }
    all.iter().try_for_each(|(file, tags)| tag(file, tags))?;
    Ok(all.len())
}

/// Saves images as an agent asks for it: a file, CATEGORY/NAME for it, its tags, and so on. Agents cannot write
/// into the project's folder from their own copy without asking the user each time.
pub fn save_all(root: &Path, all: &[&str]) -> Result<Vec<String>, String> {
    if all.is_empty() || !all.len().is_multiple_of(3) {
        return Err("Give a picture, where it goes and its tags: --add FILE CATEGORY/NAME \"robot, crane legs\"".into());
    }
    let mut saved = Vec::new();
    for one in all.chunks(3) {
        let [from, to, tags] = [one[0], one[1], one[2]];
        let done = (|| {
            let from = Path::new(from);
            let kind = kind(from).ok_or("It is not a PNG, JPEG or WebP image.")?;
            let (category, name) = to.rsplit_once('/').ok_or("Give CATEGORY/NAME for it.")?;
            let end = name.rsplit_once('.').filter(|(_, e)| KINDS.contains(&e.to_lowercase().as_str()));
            let name = proper(end.map_or(name, |(n, _)| n))?;
            let place = place(root, category)?;
            if taken(&place, &name) {
                return Err("There already is one with that name.".to_owned());
            }
            let new = place.join(format!("{name}.{kind}"));
            // Under a hidden name until it is complete, because the window shows what is there.
            let part = place.join(format!(".{name}.{}", std::process::id()));
            let copied = std::fs::copy(from, &part).and_then(|_| tag(&new, tags).map_err(std::io::Error::other)).and_then(|()| std::fs::rename(&part, &new));
            copied.map_err(|e| {
                let _ = std::fs::remove_file(&part);
                format!("Could not copy it: {e}")
            })?;
            Ok(format!("{category}/{name}.{kind}"))
        })();
        match done {
            Ok(file) => saved.push(file),
            Err(why) if saved.is_empty() => return Err(format!("{from} was not saved. {why}")),
            Err(why) => return Err(format!("Saved {}. {from} and what comes after it was not saved. {why}", saved.join(", "))),
        }
    }
    Ok(saved)
}

/// Changes when an image or its tags come, go or change. Cheap.
pub fn stamp(root: &Path) -> Option<SystemTime> {
    let time = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    let place = folder(root);
    let all = std::fs::read_dir(&place).ok()?.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir()));
    all.filter_map(|e| time(&e.path())).chain(time(&place)).max()
}

/// Where agents are to save them.
pub fn belongs(root: &Path) -> String {
    format!("{}/CATEGORY/NAME.png (or jpg or webp)", folder(root).display())
}

/// What agents and the master prompt are told. None without images.
pub fn briefing(root: &Path) -> Option<String> {
    const MOST: usize = 60;
    let files = Library::load(root).files();
    let more = if files.len() > MOST { format!(" and {} more", files.len() - MOST) } else { String::new() };
    (!files.is_empty()).then(|| format!("in {}, in a folder for each category: {}{more}", folder(root).display(), files[..files.len().min(MOST)].join(", ")))
}

/// A name that can be a file's.
fn proper(name: &str) -> Result<String, String> {
    let name = name.trim();
    match name {
        "" => Err("It needs a name.".into()),
        _ if name.starts_with('.') || name.contains(['/', '\\']) || name.chars().any(char::is_control) => Err("A name cannot start with a dot or have a slash in it.".into()),
        _ if name.len() > 120 => Err("That name is too long.".into()),
        _ => Ok(name.to_owned()),
    }
}

fn place(root: &Path, category: &str) -> Result<PathBuf, String> {
    let all = folder(root);
    let place = if category.trim().is_empty() { all } else { all.join(proper(category)?) };
    std::fs::create_dir_all(&place).map_err(|e| format!("Could not create {}: {e}", place.display()))?;
    Ok(place)
}

fn taken(place: &Path, name: &str) -> bool {
    KINDS.iter().any(|k| place.join(format!("{name}.{k}")).exists())
}

/// This name, or the same with a number.
fn free(place: &Path, name: &str) -> String {
    let numbered = (2..).map(|n| format!("{name} {n}"));
    std::iter::once(name.to_owned()).chain(numbered).find(|n| !taken(place, n)).unwrap_or_default()
}

/// Copies images in. Gives the last one.
pub fn add(root: &Path, category: &str, files: &[PathBuf]) -> Result<Option<PathBuf>, String> {
    let to = place(root, category)?;
    let mut last = None;
    for file in files {
        let name = file.file_stem().unwrap_or_default().to_string_lossy().trim_start_matches('.').to_owned();
        let kind = kind(file).ok_or_else(|| format!("{name} is not a PNG, JPEG or WebP image"))?;
        let new = to.join(format!("{}.{kind}", free(&to, if name.is_empty() { "image" } else { &name })));
        std::fs::copy(file, &new).map_err(|e| format!("Could not copy {}: {e}", file.display()))?;
        // Of an image that was here before.
        tag(&new, "")?;
        last = Some(new);
    }
    Ok(last)
}

/// Keeps an image that was on the clipboard.
pub fn keep(root: &Path, category: &str, data: &[u8], mime: &str) -> Result<Option<PathBuf>, String> {
    let to = place(root, category)?;
    let kind = match mime { "image/jpeg" => "jpg", "image/webp" => "webp", _ => "png" };
    let new = to.join(format!("{}.{kind}", free(&to, "image")));
    std::fs::write(&new, data).map_err(|e| format!("Could not save the image: {e}"))?;
    tag(&new, "")?;
    Ok(Some(new))
}

/// Gives an image another name, another category, or both. Its tags go along.
pub fn rename(root: &Path, file: &Path, name: &str, category: &str) -> Result<Option<PathBuf>, String> {
    let name = proper(name)?;
    let to = place(root, category)?;
    let kind = file.extension().unwrap_or_default().to_string_lossy();
    let new = to.join(format!("{name}.{kind}"));
    if new != file {
        // Only another way to write it, such as "Header" for "header", is not taken by itself.
        if taken(&to, &name) && !(file.parent() == Some(&to) && file.file_stem().is_some_and(|s| s.to_string_lossy() == name)) {
            return Err(format!("There already is an image called {name}."));
        }
        let tags = std::fs::read_to_string(tags_file(file)).unwrap_or_default();
        std::fs::rename(file, &new).map_err(|e| format!("Could not rename it: {e}"))?;
        untag(file)?;
        tag(&new, &tags)?;
    }
    Ok(Some(new))
}

/// Makes a category, or gives `old` another name. `files` are those in it.
pub fn category(root: &Path, old: Option<&str>, name: &str, files: &[PathBuf]) -> Result<Option<PathBuf>, String> {
    let name = proper(name)?;
    let new = folder(root).join(&name);
    if old == Some(name.as_str()) {
        return Ok(None);
    }
    if new.exists() {
        return Err(format!("There already is a category called {name}."));
    }
    match old {
        None => place(root, &name).map(|_| ())?,
        Some(old) => {
            let here = folder(root).join(old);
            if here.is_dir() {
                std::fs::rename(&here, &new).map_err(|e| format!("Could not rename it: {e}"))?;
            }
            // Those in an agent's copy come here.
            for file in files.iter().filter(|f| f.parent() != Some(&here)) {
                self::rename(root, file, &file.file_stem().unwrap_or_default().to_string_lossy(), &name)?;
            }
        }
    }
    Ok(Some(new))
}

/// Deletes images, and then the folder of their category if that is meant. Other files in there stay, and the
/// folder with them.
pub fn delete(files: &[PathBuf], category: Option<&Path>) -> Result<Option<PathBuf>, String> {
    for file in files {
        std::fs::remove_file(file).map_err(|e| format!("Could not delete {}: {e}", file.display()))?;
        untag(file)?;
    }
    if let Some(folder) = category.filter(|f| f.exists()) {
        // Tags whose image somebody moved away by hand.
        for left in inside(folder).iter().filter(|f| f.extension().is_some_and(|e| e == "tags")) {
            if !KINDS.iter().any(|k| left.with_extension(k).exists()) {
                let _ = std::fs::remove_file(left);
            }
        }
        std::fs::remove_dir(folder).map_err(|_| format!("{} has other files in it, so the folder stays.", folder.display()))?;
    }
    Ok(None)
}

/// The image at the largest size that fits into this many pixels, and that size. Small ones grow up to four
/// times. Slow for large images.
pub fn load(file: &Path, (w, h): (u32, u32)) -> Result<(Handle, u32, u32), String> {
    let read = || -> image::ImageResult<image::DynamicImage> {
        let mut decoder = ImageReader::open(file)?.with_guessed_format()?.into_decoder()?;
        let turned = decoder.orientation()?;
        let mut image = image::DynamicImage::from_decoder(decoder)?;
        image.apply_orientation(turned);
        Ok(image)
    };
    let image = read().map_err(|e| format!("Could not show {}: {e}", file.display()))?;
    let (iw, ih) = (image.width().max(1), image.height().max(1));
    let by = (w as f32 / iw as f32).min(h as f32 / ih as f32).min(4.0);
    let size = |v: u32| ((v as f32 * by).round() as u32).max(1);
    let (nw, nh) = (size(iw), size(ih));
    let image = if (nw, nh) == (iw, ih) { image } else { image.resize_exact(nw, nh, FilterType::Triangle) };
    Ok((Handle::from_rgba(nw, nh, image.into_rgba8().into_raw()), nw, nh))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Dir(PathBuf);

    impl Dir {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("aide-images-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn png(path: &Path, w: u32, h: u32) {
        image::RgbImage::from_pixel(w, h, image::Rgb([200, 100, 0])).save(path).unwrap();
    }

    #[test]
    fn images_are_added_named_sorted_and_deleted() {
        let dir = Dir::new("library");
        let root = dir.0.as_path();
        assert_eq!((Library::load(root), stamp(root), briefing(root)), (Library::default(), None, None));
        let from = root.join("Header.PNG");
        image::RgbImage::from_pixel(8, 4, image::Rgb([1, 2, 3])).save_with_format(&from, image::ImageFormat::Png).unwrap();
        let first = add(root, "ui", std::slice::from_ref(&from)).unwrap().unwrap();
        assert_eq!(first, folder(root).join("ui/Header.png"));
        // The same name again gets a number, and nothing is written over.
        assert!(add(root, "ui", &[from.clone()]).unwrap().unwrap().ends_with("ui/Header 2.png"));
        assert!(add(root, "ui", &[root.join("notes.txt")]).is_err());
        assert!(rename(root, &first, "Header 2", "ui").unwrap_err().contains("already"));
        assert!(rename(root, &first, "../x", "ui").is_err() && rename(root, &first, "", "ui").is_err());
        let moved = rename(root, &first, "top", "web pages").unwrap().unwrap();
        assert!(moved.ends_with("web pages/top.png") && moved.exists() && !first.exists());
        assert!(keep(root, "", b"x", "image/jpeg").unwrap().unwrap().ends_with("reference/image.jpg"));
        assert_eq!(Library::load(root).files(), ["ui/Header 2.png", "web pages/top.png", "image.jpg"]);
        assert!(briefing(root).unwrap().ends_with("ui/Header 2.png, web pages/top.png, image.jpg"));
        assert!(category(root, Some("ui"), "web pages", &[]).is_err());
        category(root, Some("ui"), "screens", &[]).unwrap();
        category(root, None, "empty", &[]).unwrap();
        assert_eq!(Library::load(root).categories.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["empty", "screens", "web pages"]);
        // What is not an image is never deleted.
        std::fs::write(folder(root).join("web pages/notes.md"), "keep").unwrap();
        assert!(delete(std::slice::from_ref(&moved), moved.parent()).is_err());
        assert!(!moved.exists() && folder(root).join("web pages/notes.md").exists());
        delete(&[], Some(&folder(root).join("empty"))).unwrap();
        assert!(!folder(root).join("empty").exists());
    }

    #[test]
    fn tags_find_images_and_go_along_with_them() {
        let dir = Dir::new("tags");
        let root = dir.0.as_path();
        for file in ["enemies/08-crane.png", "enemies/09.jpg", "ui/08-crane.png", "ui/v1.2.png"] {
            std::fs::create_dir_all(folder(root).join(file).parent().unwrap()).unwrap();
            png(&folder(root).join(file), 4, 4);
        }
        let find = |words: &[&str]| find(root, &Library::load(root), words);
        let tag_all = |pairs: &[&str]| tag_all(&Library::load(root), pairs);
        assert!(find(&[]).contains("enemies (2), ui (2)") && find(&[]).contains("4 without tags: enemies/08-crane.png"));
        let full = folder(root).join("ui/v1.2.png").display().to_string();
        assert_eq!(tag_all(&["enemies/08-crane.png", "Robot,  crane Legs, #rust, robot", &full, "menu, dark"]), Ok(2));
        assert_eq!(std::fs::read_to_string(folder(root).join("ui/v1.2.tags")).unwrap(), "menu, dark\n");
        assert!(find(&["robots", "rust"]).ends_with("enemies/08-crane.png: robot, crane legs, rust"));
        assert!(find(&["crane"]).contains("ui/08-crane.png: no tags"));
        assert!(find(&["dark blue"]).ends_with("ui/v1.2.png: menu, dark"), "as many of the words as there are");
        assert!(find(&["boat"]).starts_with("No reference image has boat"));
        assert!(find(&[]).contains("Tags: ") && find(&[]).contains("2 without tags"));
        let save = |all: &[&str]| save_all(root, all);
        let from = folder(root).join("ui/v1.2.png").display().to_string();
        assert_eq!(save(&[&from, "maps/12-cave.png", "Cave, water", &from, "maps/v2.5", "x"]), Ok(vec!["maps/12-cave.png".into(), "maps/v2.5.png".into()]));
        assert!(find(&["water"]).ends_with("maps/12-cave.png: cave, water"));
        for no in [&[from.as_str(), "maps/12-cave", "x"][..], &["a.txt", "maps/a", "x"], &[&from, "a", "x"], &[&from, "../../a", "x"], &[&from, "maps/a"], &["none.png", "maps/a", "x"]] {
            assert!(save(no).is_err(), "{no:?}");
        }
        category(root, Some("maps"), "places", &[]).unwrap();
        assert!(inside(&folder(root).join("places")).len() == 4 && std::fs::read_dir(folder(root).join("places")).unwrap().count() == 4, "nothing half copied stays");
        // Two that differ only in kind have the same tags, until the last one goes.
        png(&folder(root).join("places/12-cave.jpg"), 4, 4);
        delete(&[folder(root).join("places/12-cave.png")], None).unwrap();
        assert!(find(&["water"]).ends_with("places/12-cave.jpg: cave, water"));
        rename(root, &folder(root).join("places/12-cave.jpg"), "hole", "places").unwrap();
        assert!(find(&["water"]).ends_with("places/hole.jpg: cave, water") && !folder(root).join("places/12-cave.tags").exists());
        assert!(tag_all(&["", "x"]).is_err());
        // One that is wrong, and none is tagged.
        assert!(tag_all(&["enemies/09.jpg", "bird", "ui/none.png", "x"]).is_err() && !find(&["bird"]).contains("09"));
        assert!(tag_all(&["08-crane.png", "x"]).unwrap_err().contains("More than one") && tag_all(&["ui/v1.2.png"]).is_err());

        let moved = rename(root, &folder(root).join("enemies/08-crane.png"), "walker", "robots").unwrap().unwrap();
        assert!(find(&["legs"]).ends_with("robots/walker.png: robot, crane legs, rust"));
        assert!(!folder(root).join("enemies/08-crane.tags").exists());
        category(root, Some("robots"), "machines", &[]).unwrap();
        assert!(find(&["legs"]).contains("machines/walker.png: robot") && !moved.exists());
        // They go with the image, and a new one of that name starts without.
        let walker = folder(root).join("machines/walker.png");
        delete(std::slice::from_ref(&walker), None).unwrap();
        png(&root.join("walker.png"), 4, 4);
        add(root, "machines", &[root.join("walker.png")]).unwrap();
        assert!(find(&["walker"]).ends_with("walker.png: no tags"));
        std::fs::write(folder(root).join("machines/gone.tags"), "x").unwrap();
        delete(&[walker], Some(&folder(root).join("machines"))).unwrap();
        assert!(!folder(root).join("machines").exists());
    }

    #[test]
    fn pictures_fit_and_small_ones_do_not_blur_away() {
        let dir = Dir::new("sizes");
        let file = dir.0.join("a.png");
        png(&file, 400, 200);
        let size = |fit| load(&file, fit).map(|(_, w, h)| (w, h)).unwrap();
        assert_eq!((size((100, 100)), size((400, 50))), ((100, 50), (100, 50)));
        png(&file, 10, 10);
        assert_eq!(size((1000, 1000)), (40, 40));
        std::fs::write(&file, "no image").unwrap();
        assert!(load(&file, (10, 10)).is_err());
    }

    #[test]
    fn images_in_an_agents_copy_count_too() {
        let (dir, copy) = (Dir::new("shared"), Dir::new("copy"));
        let (root, copy) = (dir.0.as_path(), copy.0.as_path());
        for (place, file) in [(root, "ui/menu.png"), (copy, "ui/menu.png"), (copy, "ui/bag.png"), (copy, "maps/cave.png")] {
            std::fs::create_dir_all(folder(place).join(file).parent().unwrap()).unwrap();
            png(&folder(place).join(file), 4, 4);
        }
        std::fs::create_dir_all(folder(copy).join("empty")).unwrap();
        let places = [root.to_owned(), copy.to_owned(), root.join("missing")];
        let library = Library::everywhere(&places);
        assert_eq!(library.files(), ["maps/cave.png", "ui/menu.png", "ui/bag.png"]);
        assert!(library.category("ui").unwrap().pictures[0].file.starts_with(root));
        let files: Vec<_> = library.category("maps").unwrap().pictures.iter().map(|p| p.file.clone()).collect();
        category(root, Some("maps"), "places", &files).unwrap();
        assert!(folder(root).join("places/cave.png").exists() && !files[0].exists());
    }
}
