//! Reference images of a project: `DOCS/reference/CATEGORY/NAME.png`. Files are all there is, so agents and
//! people without AIDE find them too.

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
        Some(Picture { name, file, saved })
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

/// Changes when an image comes, goes or gets another name. Cheap.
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
    Ok(Some(new))
}

/// Gives an image another name, another category, or both.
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
        std::fs::rename(file, &new).map_err(|e| format!("Could not rename it: {e}"))?;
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
    }
    if let Some(folder) = category.filter(|f| f.exists()) {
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
