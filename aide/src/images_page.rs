//! The window with the reference images: categories, a grid, one image at full size, and sending it to an agent.

use crate::images::{self, Library, Picture};
use crate::places::Page;
use crate::screen::Spot;
use crate::ui::{self, Kind, words};
use crate::{App, MIDDLE, Message, agent, away, dialog, style};
use iced::advanced::image::{FilterMethod, Handle};
use iced::keyboard::key::{Code, Physical};
use iced::widget::{Id, column, container, image, mouse_area, opaque, operation, row, scrollable, space, stack, text};
use iced::{Border, Element, Length, Size, Task, clipboard};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const HEAD: f32 = 44.0;
const EDGE: f32 = 6.0;
const NAME: f32 = 18.0;
const GRID: &str = "images";
const FIELD: &str = "images-field";
const CATEGORY: &str = "images-category";
const TAGS: &str = "images-tags";
/// Pictures that are read at the same time. The rest of AIDE shares the threads.
const AT_ONCE: usize = 2;

/// A picture for these pixels. None if it cannot be shown.
type Shown = Option<(Handle, u32, u32)>;
type Wanted = (PathBuf, Option<SystemTime>, (u32, u32));

#[derive(Debug, Clone)]
pub enum Act {
    Open(usize),
    /// One level up.
    Back,
    /// To all categories.
    Top,
    Loaded(Wanted, Shown),
    Scrolled(f32),
    Add,
    Picked(Result<Vec<PathBuf>, String>),
    Paste,
    Pasted(Option<Clip>),
    PastedText(Option<String>),
    NewCategory,
    Edit,
    Delete,
    Name(String),
    Category(String),
    Tags(String),
    Words(String),
    Send,
    To(usize),
    /// What the open question is for.
    Sure,
    /// A file was changed. Shows the one it gives, and with true asks for its name.
    Done(Result<Option<PathBuf>, String>, bool),
}

/// An image or a list of files, as other programs copy them.
#[derive(Debug, Clone)]
pub struct Clip(Vec<u8>, String);

impl clipboard::mime::AllowedMimeTypes for Clip {
    fn allowed() -> Cow<'static, [String]> {
        ["image/png", "image/jpeg", "image/webp", "text/uri-list"].map(String::from).to_vec().into()
    }
}

impl From<(Vec<u8>, String)> for Clip {
    fn from((data, mime): (Vec<u8>, String)) -> Self {
        Self(data, mime)
    }
}

enum Ask {
    Send { to: usize, words: String },
    Image { file: PathBuf, name: String, category: String, tags: String, had: String },
    Category { old: Option<String>, name: String },
    Delete { what: String, files: Vec<PathBuf>, folder: Option<PathBuf> },
}

#[derive(Default)]
pub struct Gallery {
    library: Library,
    category: Option<String>,
    at: usize,
    /// The image at `at` fills the page.
    full: bool,
    ask: Option<Ask>,
    /// Which field of an image Tab went on to.
    field: usize,
    wrong: Option<String>,
    scrolled: f32,
    /// Small pictures, and the large one. Kept while the page is closed.
    small: HashMap<Wanted, Shown>,
    large: Option<(Wanted, Shown)>,
    loading: HashSet<Wanted>,
}

enum Cell<'a> {
    Category(&'a images::Category),
    Picture(&'a Picture),
}

impl Gallery {
    fn cells(&self) -> Vec<Cell<'_>> {
        match self.category.as_ref().and_then(|c| self.library.category(c)) {
            Some(c) => c.pictures.iter().map(Cell::Picture).collect(),
            None => self.library.categories.iter().map(Cell::Category).chain(self.library.loose.iter().map(Cell::Picture)).collect(),
        }
    }

    fn picture(&self) -> Option<&Picture> {
        match self.cells().into_iter().nth(self.at) {
            Some(Cell::Picture(p)) => Some(p),
            _ => None,
        }
    }

    fn category_name(&self) -> &str {
        self.category.as_deref().unwrap_or_default()
    }

    /// Takes over what is on disk now, and stays at the same image.
    fn renew(&mut self, library: Library) {
        let file = self.picture().map(|p| p.file.clone());
        self.library = library;
        if self.category.as_ref().is_some_and(|c| self.library.category(c).is_none()) {
            (self.category, self.full) = (None, false);
        }
        if let Some(file) = file {
            self.find(&file);
        }
        self.at = self.at.min(self.cells().len().saturating_sub(1));
        self.full &= self.picture().is_some();
    }

    /// Goes to an image or a category that is on this level.
    fn find(&mut self, file: &Path) -> bool {
        let is = |c: &Cell| match c {
            Cell::Picture(p) => p.file == file,
            Cell::Category(c) => file.file_name().is_some_and(|n| n.to_string_lossy() == c.name) && file.is_dir(),
        };
        let found = self.cells().iter().position(is);
        self.at = found.unwrap_or(self.at);
        found.is_some()
    }
}

/// Columns, and rows that fit at once: twelve each on a large screen, and seven on a small one.
pub fn grid(size: Size) -> (usize, usize) {
    let (w, h) = (size.width, size.height - HEAD);
    let all = ((w / 104.0).min(h / 96.0) as usize).clamp(7, 12);
    (all.min((w / 90.0) as usize).max(1), all.min((h / 70.0) as usize).max(1))
}

fn cell(size: Size) -> Size {
    let (columns, rows) = grid(size);
    Size::new(((size.width - 12.0) / columns as f32).floor(), ((size.height - HEAD) / rows as f32).floor())
}

fn real(size: Size, dpi: f32) -> (u32, u32) {
    ((size.width * dpi).max(1.0) as u32, (size.height * dpi).max(1.0) as u32)
}

fn act(a: Act) -> Message {
    Message::Images(a)
}

impl App {
    fn root(&self) -> Option<PathBuf> {
        self.here.project.as_ref().map(|p| p.root().to_owned())
    }

    fn image_places(&self) -> Vec<PathBuf> {
        self.here.project.as_ref().map(|p| p.image_places()).unwrap_or_default()
    }

    pub(super) fn open_images(&mut self) -> Task<Message> {
        if self.root().is_none() {
            return Task::none();
        }
        let small = std::mem::take(&mut self.gallery.small);
        // Those of files that are gone need not stay forever.
        let small = if small.len() > 1000 { HashMap::new() } else { small };
        self.gallery = Gallery { library: Library::everywhere(&self.image_places()), small, loading: std::mem::take(&mut self.gallery.loading), ..Gallery::default() };
        self.extras.page = Some(Page::Images);
        self.extras.timeline = false;
        Task::batch([operation::focus(Id::new("nothing")), self.go(Spot::Images), self.paint()])
    }

    /// The files may have changed.
    pub(super) fn renew_images(&mut self) -> Task<Message> {
        if self.root().is_some() && self.extras.page == Some(Page::Images) {
            self.gallery.renew(Library::everywhere(&self.image_places()));
            return self.load_images();
        }
        Task::none()
    }

    fn picture_size(&self) -> (Size, Size) {
        let page = self.places().page.size();
        let one = cell(page);
        let small = Size::new(one.width - 2.0 * EDGE, one.height - 2.0 * EDGE - NAME);
        (small, Size::new(page.width - 2.0 * EDGE, page.height - HEAD - 2.0 * EDGE))
    }

    /// Has the pictures read that are on show and not there yet, the large one first.
    pub(super) fn load_images(&mut self) -> Task<Message> {
        let Some(dpi) = self.dpi.filter(|_| self.extras.page == Some(Page::Images)) else { return Task::none() };
        let (small, large) = self.picture_size();
        let (small, large) = (real(small, dpi), real(large, dpi));
        let g = &self.gallery;
        let want = |p: &Picture, size| (p.file.clone(), p.saved, size);
        let mut wanted = Vec::new();
        if let Some(p) = g.picture().filter(|_| g.full) {
            wanted.extend(Some(want(p, large)).filter(|w| g.large.as_ref().is_none_or(|l| l.0 != *w)));
        }
        let cells = g.cells();
        let pictures = cells.iter().flat_map(|c| match c {
            Cell::Picture(p) => std::slice::from_ref(*p),
            Cell::Category(c) => &c.pictures[..c.pictures.len().min(4)],
        });
        wanted.extend(pictures.map(|p| want(p, small)).filter(|w| !g.small.contains_key(w)));
        let room = AT_ONCE.saturating_sub(g.loading.len());
        let wanted: Vec<_> = wanted.into_iter().filter(|w| !g.loading.contains(w)).take(room).collect();
        Task::batch(wanted.into_iter().map(|w| {
            self.gallery.loading.insert(w.clone());
            away(move || (images::load(&w.0, w.2).ok(), w), |(picture, w)| act(Act::Loaded(w, picture)))
        }))
    }

    /// Keeps the chosen one in view.
    fn show_cell(&self) -> Task<Message> {
        let page = self.places().page.size();
        let (height, shown) = (cell(page).height, page.height - HEAD);
        let top = (self.gallery.at / grid(page).0) as f32 * height;
        let y = self.gallery.scrolled.max(top + height - shown).min(top);
        operation::scroll_to(GRID, scrollable::AbsoluteOffset { x: 0.0, y })
    }

    fn ask(&mut self, ask: Ask) -> Task<Message> {
        let spot = match ask {
            Ask::Send { .. } => Spot::Sending,
            _ => Spot::Asking,
        };
        let typed = !matches!(ask, Ask::Delete { .. });
        (self.gallery.ask, self.gallery.wrong, self.gallery.field) = (Some(ask), None, 0);
        let go = self.go(spot);
        if typed { Task::batch([go, operation::focus(FIELD), operation::select_all(FIELD)]) } else { go }
    }

    fn answered(&mut self) -> Task<Message> {
        (self.gallery.ask, self.gallery.wrong) = (None, None);
        Task::batch([operation::focus(Id::new("nothing")), self.go(Spot::Images)])
    }

    /// Changes files off the drawing thread. `name` asks for a name afterwards.
    fn change_images(&self, name: bool, work: impl FnOnce(&Path) -> Result<Option<PathBuf>, String> + Send + 'static) -> Task<Message> {
        let Some(root) = self.root() else { return Task::none() };
        away(move || work(&root), move |done| act(Act::Done(done, name)))
    }

    fn add_images(&self, files: Vec<PathBuf>) -> Task<Message> {
        let (category, one) = (self.gallery.category_name().to_owned(), files.len() == 1);
        self.change_images(one, move |root| images::add(root, &category, &files))
    }

    pub(super) fn images(&mut self, what: Act) -> Task<Message> {
        match what {
            Act::Loaded(wanted, picture) => {
                self.gallery.loading.remove(&wanted);
                let g = &mut self.gallery;
                let large = g.full && g.picture().is_some_and(|p| p.file == wanted.0) && !g.small.keys().any(|k| k.2 == wanted.2);
                let small = self.dpi.map(|dpi| real(self.picture_size().0, dpi));
                if Some(wanted.2) == small {
                    self.gallery.small.insert(wanted, picture);
                } else if large {
                    self.gallery.large = Some((wanted, picture));
                }
                return self.load_images();
            }
            // Late news for a page that is closed.
            _ if self.extras.page != Some(Page::Images) => {}
            Act::Scrolled(y) => self.gallery.scrolled = y,
            Act::Open(at) => {
                let g = &mut self.gallery;
                g.at = at;
                match g.cells().into_iter().nth(at) {
                    Some(Cell::Category(c)) => {
                        let name = c.name.clone();
                        (g.category, g.at, g.scrolled) = (Some(name), 0, 0.0);
                        return Task::batch([self.show_cell(), self.load_images()]);
                    }
                    Some(Cell::Picture(_)) => g.full = true,
                    None => {}
                }
                return self.load_images();
            }
            Act::Back => {
                let g = &mut self.gallery;
                if g.ask.is_some() {
                    return self.answered();
                }
                if g.full {
                    (g.full, g.large) = (false, None);
                    return Task::batch([self.show_cell(), self.load_images()]);
                }
                let Some(category) = g.category.take() else { return self.go(Spot::Agent) };
                g.at = g.library.categories.iter().position(|c| c.name == category).unwrap_or(0);
                return Task::batch([self.show_cell(), self.load_images()]);
            }
            Act::Top => {
                self.gallery.full = false;
                return self.images(Act::Back);
            }
            Act::Add => return away(dialog::images, |found| act(Act::Picked(found))),
            Act::Picked(Ok(files)) if files.is_empty() => {}
            Act::Picked(Ok(files)) => return self.add_images(files),
            Act::Picked(Err(why)) => self.here.notice = Some(why),
            Act::Paste => return clipboard::read_data::<Clip>().map(|clip| act(Act::Pasted(clip))),
            Act::Pasted(Some(Clip(data, mime))) if mime.starts_with("image/") => {
                let category = self.gallery.category_name().to_owned();
                return self.change_images(true, move |root| images::keep(root, &category, &data, &mime));
            }
            Act::Pasted(Some(Clip(data, _))) => return self.images(Act::PastedText(Some(String::from_utf8_lossy(&data).into_owned()))),
            // Not every desktop gives more than text.
            Act::Pasted(None) => return clipboard::read().map(|t| act(Act::PastedText(t))),
            Act::PastedText(copied) => {
                let files = dialog::paths(&copied.unwrap_or_default());
                if !files.is_empty() {
                    return self.add_images(files);
                }
                self.here.notice = Some("There is no image to paste".into());
            }
            Act::NewCategory => return self.ask(Ask::Category { old: None, name: String::new() }),
            Act::Edit => {
                let category = self.gallery.category_name().to_owned();
                let ask = match self.gallery.cells().into_iter().nth(self.gallery.at) {
                    Some(Cell::Picture(p)) => Ask::Image { file: p.file.clone(), name: p.name.clone(), category, tags: p.tags.clone(), had: p.tags.clone() },
                    Some(Cell::Category(c)) => Ask::Category { old: Some(c.name.clone()), name: c.name.clone() },
                    None => return Task::none(),
                };
                return self.ask(ask);
            }
            Act::Delete => {
                let Some(root) = self.root() else { return Task::none() };
                let ask = match self.gallery.cells().into_iter().nth(self.gallery.at) {
                    Some(Cell::Picture(p)) => Ask::Delete { what: p.name.clone(), files: vec![p.file.clone()], folder: None },
                    Some(Cell::Category(c)) => {
                        let what = match c.pictures.len() {
                            0 => c.name.clone(),
                            1 => format!("{} and its image", c.name),
                            n => format!("{} and its {n} images", c.name),
                        };
                        let files = c.pictures.iter().map(|p| p.file.clone()).collect();
                        Ask::Delete { what, files, folder: Some(images::folder(&root).join(&c.name)) }
                    }
                    None => return Task::none(),
                };
                return self.ask(ask);
            }
            Act::Name(new) => {
                if let Some(Ask::Image { name, .. } | Ask::Category { name, .. }) = &mut self.gallery.ask {
                    *name = new;
                }
            }
            Act::Category(new) => {
                if let Some(Ask::Image { category, .. }) = &mut self.gallery.ask {
                    *category = new;
                }
            }
            Act::Tags(new) => {
                if let Some(Ask::Image { tags, .. }) = &mut self.gallery.ask {
                    *tags = new;
                }
            }
            Act::Words(new) => {
                if let Some(Ask::Send { words, .. }) = &mut self.gallery.ask {
                    *words = new;
                }
            }
            Act::Send if self.gallery.picture().is_none() => {}
            Act::Send => {
                let first = (0..4).map(|n| (self.here.focus + n) % 4).find(|&i| self.is_open(i));
                match first {
                    Some(to) => return self.ask(Ask::Send { to, words: String::new() }),
                    None => self.here.notice = Some("No agent is open".into()),
                }
            }
            Act::To(i) => {
                if let Some(Ask::Send { to, .. }) = self.gallery.ask.as_mut().filter(|_| matches!(self.here.corners[i], crate::Corner::Open { .. })) {
                    *to = i;
                }
                return operation::focus(FIELD);
            }
            Act::Sure => return self.answer_images(),
            Act::Done(Err(why), _) => {
                if self.gallery.ask.is_some() {
                    self.gallery.wrong = Some(why);
                } else {
                    self.here.notice = Some(why);
                }
                return self.renew_images();
            }
            Act::Done(Ok(file), name) => {
                let closed = if self.gallery.ask.is_some() { self.answered() } else { Task::none() };
                let renewed = self.renew_images();
                let Some(file) = file else { return Task::batch([closed, renewed]) };
                if !self.gallery.find(&file) && !file.is_dir() {
                    // It went to another category, so that one opens.
                    let category = file.parent().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned());
                    self.gallery.category = category.filter(|c| self.gallery.library.category(c).is_some());
                    self.gallery.find(&file);
                }
                let asked = if name { self.images(Act::Edit) } else { Task::none() };
                return Task::batch([closed, renewed, self.show_cell(), self.load_images(), asked]);
            }
        }
        Task::none()
    }

    fn answer_images(&mut self) -> Task<Message> {
        match &self.gallery.ask {
            Some(Ask::Send { to, words }) => {
                let (to, words) = (*to, words.trim().to_owned());
                let Some(p) = self.gallery.picture() else { return self.answered() };
                let (name, file) = (p.name.clone(), p.file.display());
                let message = match words.is_empty() {
                    true => format!("Look at this reference image and use it for your work: {file}"),
                    false => format!("{words}\n\nReference image: {file}"),
                };
                self.here.notice = Some(format!("Sent {name} to {}", agent::name(to)));
                let sent = self.tell(to, &message);
                Task::batch([sent, self.answered()])
            }
            Some(Ask::Image { file, name, category, tags, had }) => {
                let (file, name, category) = (file.clone(), name.clone(), category.clone());
                // An agent may have tagged it meanwhile, and that stays.
                let tags = Some(tags.clone()).filter(|t| t != had);
                self.change_images(false, move |root| {
                    let new = images::rename(root, &file, &name, &category)?;
                    if let Some(tags) = tags {
                        images::tag(new.as_deref().unwrap_or(&file), &tags)?;
                    }
                    Ok(new)
                })
            }
            Some(Ask::Category { old, name }) => {
                let (old, name) = (old.clone(), name.clone());
                let there = old.as_deref().and_then(|o| self.gallery.library.category(o));
                let files: Vec<_> = there.map(|c| c.pictures.iter().map(|p| p.file.clone()).collect()).unwrap_or_default();
                self.change_images(false, move |root| images::category(root, old.as_deref(), &name, &files))
            }
            Some(Ask::Delete { files, folder, .. }) => {
                let (files, folder) = (files.clone(), folder.clone());
                self.change_images(false, move |_| images::delete(&files, folder.as_deref()))
            }
            None => Task::none(),
        }
    }

    pub(super) fn image_key(&mut self, key: &Physical) -> Task<Message> {
        let Physical::Code(key) = *key else { return Task::none() };
        if self.gallery.ask.is_some() {
            return match key {
                Code::Escape => self.images(Act::Back),
                Code::Enter | Code::NumpadEnter => self.images(Act::Sure),
                Code::Tab if matches!(self.gallery.ask, Some(Ask::Image { .. })) => {
                    self.gallery.field = (self.gallery.field + 1) % 3;
                    let to = [FIELD, CATEGORY, TAGS][self.gallery.field];
                    Task::batch([operation::focus(to), operation::select_all(to)])
                }
                Code::ArrowLeft | Code::ArrowUp | Code::ArrowRight | Code::ArrowDown => {
                    let Some(Ask::Send { to, .. }) = self.gallery.ask else { return Task::none() };
                    let by = if matches!(key, Code::ArrowLeft | Code::ArrowUp) { 3 } else { 1 };
                    let next = (1..=4).map(|n| (to + n * by) % 4).find(|&i| self.is_open(i));
                    self.images(Act::To(next.unwrap_or(to)))
                }
                _ => Task::none(),
            };
        }
        let columns = grid(self.places().page.size()).0;
        let g = &mut self.gallery;
        let count = g.cells().len();
        let (at, last) = (g.at, count.saturating_sub(1));
        let to = match key {
            Code::Escape | Code::Backspace => return self.images(Act::Back),
            Code::Delete => return self.images(Act::Delete),
            Code::Enter | Code::NumpadEnter if g.full => return self.images(Act::Send),
            Code::Enter | Code::NumpadEnter => return self.images(Act::Open(at)),
            Code::ArrowLeft => at.saturating_sub(1),
            Code::ArrowRight => (at + 1).min(last),
            Code::ArrowUp if !g.full => at.checked_sub(columns).unwrap_or(at),
            // Into the last row, also where that is short.
            Code::ArrowDown if !g.full && at / columns < last / columns => (at + columns).min(last),
            _ => at,
        };
        // At full size there are only images to go to.
        if !g.full || matches!(g.cells().get(to), Some(Cell::Picture(_))) {
            g.at = to;
        }
        Task::batch([self.show_cell(), self.load_images()])
    }

    fn small_picture(&self, p: &Picture, fit: Size, dpi: f32) -> Element<'_, Message> {
        let wanted = (p.file.clone(), p.saved, real(self.picture_size().0, dpi));
        let Some(Some((picture, w, h))) = self.gallery.small.get(&wanted) else { return space().into() };
        let (w, h) = (*w as f32 / dpi, *h as f32 / dpi);
        let by = (fit.width / w).min(fit.height / h).min(1.0);
        let filter = if by < 0.99 { FilterMethod::Linear } else { FilterMethod::Nearest };
        image(picture.clone()).width(w * by).height(h * by).filter_method(filter).into()
    }

    pub(super) fn images_page(&self, dpi: f32) -> Element<'_, Message> {
        let g = &self.gallery;
        let cells = g.cells();
        let quiet = |t: String| words(t).size(12).color(style::quiet());

        // Where this is, each part a way back.
        let title = |t: &str| text(t.to_owned()).size(15).font(ui::bold()).color(style::ink()).wrapping(text::Wrapping::None);
        let level = 1 + usize::from(g.category.is_some()) + usize::from(g.full);
        let mut head = row![].spacing(4).align_y(MIDDLE);
        let parts = [Some("Reference images"), g.category.as_deref(), g.picture().filter(|_| g.full).map(|p| p.name.as_str())];
        for (n, part) in parts.into_iter().flatten().enumerate() {
            if n > 0 {
                head = head.push(quiet("/".into()));
            }
            head = match n + 1 < level {
                true => head.push(ui::button_in(title(part), style::ink(), Kind::Bare).padding([4, 8]).on_press(act(if n + 2 < level { Act::Top } else { Act::Back }))),
                false => head.push(container(title(part)).padding([4, 8])),
            };
        }
        head = head.push(space::horizontal());
        if g.full {
            head = head.push(ui::push("Send to agent", Kind::Main, act(Act::Send)));
        } else {
            head = head.push(ui::push("Add images…", Kind::Main, act(Act::Add)));
            head = head.push_maybe(g.category.is_none().then(|| ui::push("New category", Kind::Plain, act(Act::NewCategory))));
        }
        if !cells.is_empty() {
            head = head.push(ui::push("Edit", Kind::Plain, act(Act::Edit))).push(ui::push("Delete", Kind::Plain, act(Act::Delete)));
        }
        let head = container(head.spacing(6)).height(HEAD).center_y(HEAD).padding([0.0, EDGE]);

        let page = self.places().page.size();
        let body: Element<'_, Message> = if g.full {
            let picture: Element<'_, Message> = match &g.large {
                Some((wanted, Some((picture, w, h)))) if g.picture().is_some_and(|p| p.file == wanted.0) => {
                    let (w, h) = (*w as f32 / dpi, *h as f32 / dpi);
                    mouse_area(image(picture.clone()).width(w).height(h).filter_method(FilterMethod::Nearest)).on_press(act(Act::Back)).into()
                }
                Some((wanted, None)) if g.picture().is_some_and(|p| p.file == wanted.0) => quiet("This image cannot be shown".into()).into(),
                _ => space().into(),
            };
            container(picture).center_x(Length::Fill).center_y(Length::Fill).into()
        } else if cells.is_empty() {
            container(quiet("No images yet".into())).center_x(Length::Fill).center_y(Length::Fill).into()
        } else {
            let (columns, one) = (grid(page).0, cell(page));
            let fit = Size::new(one.width - 2.0 * EDGE, one.height - 2.0 * EDGE - NAME);
            let show = |(i, c): (usize, &Cell<'_>)| {
                let (inside, name, count): (Element<'_, Message>, _, _) = match c {
                    Cell::Picture(p) => (self.small_picture(p, fit, dpi), &p.name, None),
                    // Up to four of what is in there.
                    Cell::Category(c) => {
                        let half = Size::new((fit.width - 4.0) / 2.0, (fit.height - 4.0) / 2.0);
                        let small = |n: usize| {
                            let picture = c.pictures.get(n).map_or_else(|| space().into(), |p| self.small_picture(p, half, dpi));
                            let back = move |_: &iced::Theme| ui::filled(style::ink().scale_alpha(0.06), 4.0);
                            container(picture).center_x(half.width).center_y(half.height).style(back)
                        };
                        let four = column![row![small(0), small(1)].spacing(4), row![small(2), small(3)].spacing(4)].spacing(4);
                        (four.into(), &c.name, Some(c.pictures.len()))
                    }
                };
                let label = words(name.clone()).size(12).color(style::ink());
                let label = row![container(label).clip(true).width(Length::Shrink)].push_maybe(count.map(|n| quiet(n.to_string()))).spacing(6);
                let inside = column![container(inside).center_x(fit.width).center_y(fit.height), container(label).center_x(fit.width).height(NAME).clip(true)];
                let kind = if i == g.at { Kind::On } else { Kind::Bare };
                ui::button_in(inside, style::accent(), kind).width(one.width).height(one.height).padding(EDGE).on_press(act(Act::Open(i))).into()
            };
            let all: Vec<_> = cells.iter().enumerate().collect();
            let rows = all.chunks(columns).map(|line| row(line.iter().map(|&c| show(c))).into());
            ui::scroll(column(rows)).id(Id::new(GRID)).on_scroll(|v| act(Act::Scrolled(v.absolute_offset().y))).into()
        };
        let all = column![head, body];
        let Some(ask) = &g.ask else { return all.into() };
        let around = mouse_area(space().width(Length::Fill).height(Length::Fill)).on_press(act(Act::Back));
        stack![all, opaque(around), container(opaque(self.image_question(ask))).center_x(Length::Fill).center_y(Length::Fill)].into()
    }

    fn image_question(&self, ask: &Ask) -> Element<'_, Message> {
        let title = |t: String| text(t).size(15).font(ui::bold()).color(style::ink());
        let field = |value: &str, hint: &str, change: fn(String) -> Act| ui::field(value, hint, 300.0, move |t| act(change(t)));
        let labeled = |name: &'static str, field: Element<'static, Message>| row![container(words(name)).width(80), field].spacing(10).align_y(MIDDLE);
        let (inside, sure): (Element<'_, Message>, _) = match ask {
            Ask::Send { to, words: typed } => {
                let name = self.gallery.picture().map(|p| p.name.clone()).unwrap_or_default();
                let agents = (0..4).map(|i| {
                    let inside = row![self.light(i), words(agent::name(i))].spacing(7).align_y(MIDDLE);
                    let kind = if i == *to { Kind::On } else { Kind::Plain };
                    ui::button_in(inside, agent::color(i), kind).on_press_maybe(self.is_open(i).then(|| act(Act::To(i)))).into()
                });
                (column![title(format!("Send {name} to")), row(agents).spacing(6), field(typed, "Message (optional)", Act::Words).width(Length::Fill).id(FIELD)].spacing(12).into(), "Send")
            }
            Ask::Image { name, category, tags, .. } => {
                let there = self.gallery.library.categories.iter().map(|c| {
                    let kind = if c.name == *category { Kind::On } else { Kind::Plain };
                    ui::button_in(words(c.name.clone()).size(12), style::accent(), kind).padding([3, 9]).on_press(act(Act::Category(c.name.clone()))).into()
                });
                let there = container(row(there).spacing(6).wrap()).max_height(90).clip(true).padding(iced::Padding { left: 90.0, ..Default::default() });
                let fields = column![
                    labeled("Name", field(name, "", Act::Name).id(FIELD).into()),
                    labeled("Category", field(category, "None", Act::Category).id(CATEGORY).into()),
                    there,
                    labeled("Tags", field(tags, "None", Act::Tags).id(TAGS).into()),
                ];
                (column![title("Edit image".into()), fields.spacing(8)].spacing(12).into(), "Save")
            }
            Ask::Category { old, name } => {
                let what = if old.is_some() { "Rename category" } else { "New category" };
                (column![title(what.into()), labeled("Name", field(name, "", Act::Name).id(FIELD).into())].spacing(12).into(), "Save")
            }
            Ask::Delete { what, .. } => (column![title(format!("Delete {what}?")), words("This cannot be undone.").size(12).color(style::quiet())].spacing(8).into(), "Delete"),
        };
        let wrong = self.gallery.wrong.as_ref().map(|why| text(why.clone()).size(12).color(style::attention()));
        let buttons = row![space::horizontal(), ui::push("Cancel", Kind::Plain, act(Act::Back)), ui::push(sure, Kind::Main, act(Act::Sure))].spacing(8);
        let face = |_: &iced::Theme| {
            let now = style::now();
            container::Style {
                background: Some(style::color(style::mix(now.ground, now.ink, 0.07)).into()),
                border: Border { color: style::accent().scale_alpha(0.8), width: 1.0, radius: ui::ROUND.into() },
                ..Default::default()
            }
        };
        container(column![inside].push_maybe(wrong).push(buttons).spacing(14)).width(440).padding(18).style(face).into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_grid_follows_the_screen() {
        let page = |w: f32, h: f32| grid(Size::new(w - 12.0, h - 86.0));
        assert_eq!([page(2560.0, 1440.0), page(1920.0, 1080.0), page(1600.0, 1000.0), page(1366.0, 768.0)], [(12, 12), (9, 9), (9, 9), (7, 7)]);
        for (w, h) in [(2560.0, 1440.0), (1366.0, 768.0), (640.0, 480.0), (100.0, 100.0)] {
            let size = Size::new(w, h);
            let ((columns, _), one) = (grid(size), cell(size));
            assert!(columns as f32 * one.width <= w, "{w} {h}");
        }
    }
}
