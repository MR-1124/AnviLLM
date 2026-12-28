//! Projects and recent chats.
//!
//! Every line has the same height, so the lines on screen follow directly from the scroll
//! position. Slint only gets those, however many chats there are.

use std::collections::HashSet;

use crate::app::Chat;
use crate::projects::Project;
use crate::SideItem;

const PROJECTS: &str = "Projects";
pub const ROW: f32 = 34.0;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Line {
    Title(&'static str),
    Project(u32),
    Chat { index: u32, nested: bool },
}

#[derive(Default)]
pub struct Sidebar {
    lines: Vec<Line>,
    /// Ids of the chats to list instead of all, during a search.
    pub found: Option<Vec<String>>,
    pub scroll: f32,
}

impl Sidebar {
    /// List the lines again after a chat or project changed.
    pub fn rebuild(&mut self, projects: &[Project], chats: &[Chat]) {
        self.lines.clear();
        if let Some(found) = &self.found {
            let ids: HashSet<&String> = found.iter().collect();
            let fits = chats.iter().enumerate().filter(|(_, chat)| ids.contains(&chat.id));
            let lines = fits.map(|(index, _)| Line::Chat { index: index as u32, nested: false });
            self.lines.push(Line::Title(if found.is_empty() { "No chat found" } else { "Found" }));
            self.lines.extend(lines);
            return;
        }
        let chat_lines = |project: Option<usize>| {
            let nested = project.is_some();
            chats
                .iter()
                .enumerate()
                .filter(move |(_, chat)| chat.project == project)
                .map(move |(index, _)| Line::Chat { index: index as u32, nested })
        };
        self.lines.push(Line::Title(PROJECTS));
        for (index, project) in projects.iter().enumerate() {
            self.lines.push(Line::Project(index as u32));
            if project.open {
                self.lines.extend(chat_lines(Some(index)));
            }
        }
        self.lines.push(Line::Title("Recents"));
        self.lines.extend(chat_lines(None));
    }

    /// The chat in the first line, for the Enter key.
    pub fn first_chat(&self) -> Option<usize> {
        self.lines.iter().find_map(|line| match line {
            Line::Chat { index, .. } => Some(*index as usize),
            _ => None,
        })
    }

    pub fn height(&self) -> f32 {
        self.lines.len() as f32 * ROW + 8.0
    }

    pub fn visible(
        &mut self,
        view: f32,
        projects: &[Project],
        chats: &[Chat],
        (current, confirm_delete, renaming): (usize, Option<usize>, Option<&str>),
    ) -> Vec<SideItem> {
        self.scroll = self.scroll.clamp(0.0, (self.height() - view).max(0.0));
        let first = (self.scroll / ROW) as usize;
        let count = (view / ROW).ceil() as usize + 1;
        self.lines
            .iter()
            .enumerate()
            .skip(first)
            .take(count)
            .map(|(row, &line)| {
                let base = SideItem { y: row as f32 * ROW, ..Default::default() };
                match line {
                    Line::Title(text) => {
                        SideItem { text: text.into(), id: (text == PROJECTS) as i32, ..base }
                    },
                    Line::Project(id) => SideItem {
                        kind: 1,
                        id: id as i32,
                        text: projects[id as usize].name.as_str().into(),
                        open: projects[id as usize].open,
                        ..base
                    },
                    Line::Chat { index, nested } => SideItem {
                        kind: 2,
                        id: index as i32,
                        text: match confirm_delete == Some(index as usize) {
                            true => "Delete permanently?".into(),
                            false => chats[index as usize].title.as_str().into(),
                        },
                        confirm: confirm_delete == Some(index as usize),
                        renaming: renaming == Some(&chats[index as usize].id),
                        nested,
                        current: index as usize == current,
                        ..base
                    },
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chat(project: Option<usize>) -> Chat {
        Chat::new(project)
    }

    #[test]
    fn closed_projects_hide_their_chats() {
        let mut projects = [Project { id: "p".to_owned(), name: "P".to_owned(), open: false, folder: None, instructions: String::new() }];
        let chats = [chat(Some(0)), chat(None)];
        let mut sidebar = Sidebar::default();
        sidebar.rebuild(&projects, &chats);
        assert_eq!(sidebar.lines.len(), 4);
        projects[0].open = true;
        sidebar.rebuild(&projects, &chats);
        assert_eq!(sidebar.lines[2], Line::Chat { index: 0, nested: true });
    }

    #[test]
    fn a_search_lists_only_what_was_found() {
        let chats = [chat(Some(0)), chat(None)];
        let mut sidebar = Sidebar { found: Some(vec![chats[1].id.clone()]), ..Sidebar::default() };
        sidebar.rebuild(&[], &chats);
        assert_eq!((sidebar.lines.len(), sidebar.first_chat()), (2, Some(1)));
        sidebar.found = Some(Vec::new());
        sidebar.rebuild(&[], &chats);
        assert_eq!(sidebar.first_chat(), None);
    }

    #[test]
    fn only_lines_on_screen_are_built() {
        let chats: Vec<Chat> = (0..5_000).map(|_| chat(None)).collect();
        let mut sidebar = Sidebar { scroll: 1e9, ..Default::default() };
        sidebar.rebuild(&[], &chats);
        let items = sidebar.visible(680.0, &[], &chats, (4_999, None, None));
        assert!(items.len() <= 21);
        assert!(items.last().unwrap().current);
    }
}
